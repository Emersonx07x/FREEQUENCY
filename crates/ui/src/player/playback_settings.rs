pub const PLAYBACK_SPEED_TITLE: &str = localization::msgid("Playback speed");
pub const PRESERVE_PITCH_TITLE: &str = localization::msgid("Preserve pitch");
use crate::widgets::forms::selection_buttons_unconnected;
use crate::widgets::scale::{
    install_scale_scroll_forwarding, install_sliding_value_bubble, install_value_reset,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gtk::glib;
use localization::tr;
use playback::{
    CROSSFADE_MARKS, DEFAULT_CROSSFADE_SECONDS, DEFAULT_PLAYBACK_RATE, MAX_CROSSFADE_SECONDS,
    MAX_PLAYBACK_RATE, MIN_CROSSFADE_SECONDS, MIN_PLAYBACK_RATE, PLAYBACK_RATE_MARKS,
    PlaybackTransitionMode,
};

use crate::player::PlayerUi;

const PLAYBACK_RATE_COMMIT_DELAY: Duration = Duration::from_millis(200);
const PLAYBACK_SETTINGS_SCALE_WIDTH: i32 = 180;

/// Playback settings on `button`. With `panels` they end in the sidebar's switches, which the
/// fullscreen video's copy leaves out.
pub fn configure_playback_settings_popover(
    button: &gtk::MenuButton,
    shell: &Rc<crate::shell::shell::Shell>,
    panels: bool,
) {
    let shell = Rc::downgrade(shell);
    // The popover opens on the page it was closed on, until the app exits.
    let on_equalizer = Rc::new(Cell::new(false));
    button.set_create_popup_func(move |button| {
        if let Some(shell) = shell.upgrade() {
            button.set_popover(Some(&playback_settings_popover(
                &shell,
                &on_equalizer,
                panels,
            )));
        }
    });
}

fn playback_settings_popover(
    window: &Rc<crate::shell::shell::Shell>,
    on_equalizer: &Rc<Cell<bool>>,
    panels: bool,
) -> gtk::Popover {
    let shell = &window.player_ui;
    let settings = window.settings.current.borrow().clone();
    let playback = settings.playback;
    let local_output = window.products.playback.playback_output().is_local();
    let extras = panels && shell.dock_extras_active();
    if extras {
        // The desktop menu starts at Extras on every opening.
        on_equalizer.set(false);
    }

    let resource = "player/playback_settings.ui";
    let builder = crate::ui_resource::builder(resource);
    crate::objects!(builder, resource, {
        popover: gtk::Popover,
        settings_group: adw::PreferencesGroup,
        queue: adw::SwitchRow,
        lyrics: adw::SwitchRow,
        visualizer: adw::SwitchRow,
        combine: adw::SwitchRow,
        video: adw::SwitchRow,
        audio_output: adw::ActionRow,
        bit_perfect: adw::ActionRow,
        bit_perfect_switch: gtk::Switch,
        bit_perfect_tip: gtk::MenuButton,
        bit_perfect_holding: gtk::Label,
        bit_perfect_settings: gtk::Label,
        pages: gtk::Stack,
        settings_page: gtk::ScrolledWindow,
        settings_content: gtk::Box,
        equalizer: adw::ActionRow,
        equalizer_state: gtk::Label,
        equalizer_page: gtk::Box,
        equalizer_back: gtk::Button,
        equalizer_host: gtk::Box,
        equalizer_header: gtk::CenterBox,
        equalizer_scroller: gtk::ScrolledWindow,
    });
    // The popover stays inside the window, above its button: each page scrolls in the height
    // between the button and the window's top, whatever room the compositor has outside it.
    let settings_scroller = settings_page.clone();
    if extras {
        popover.set_has_arrow(false);
    }
    let interface_group = if extras {
        let audio_group = adw::PreferencesGroup::new();
        // Move the original rows, retaining their device and EQ callbacks.
        settings_group.remove(&audio_output);
        settings_group.remove(&bit_perfect);
        settings_group.remove(&equalizer);
        audio_group.add(&audio_output);
        audio_group.add(&bit_perfect);
        audio_group.add(&equalizer);
        let interface_group = adw::PreferencesGroup::new();
        install_quick_settings_tabs(&settings_content, &settings_group, &audio_group, &interface_group);
        interface_group
    } else {
        settings_group.clone()
    };
    let timer_scroller = extras.then(|| install_dock_extras(
        shell, &popover, &pages, &settings_page, &settings_content,
    ));
    if panels {
        let weak = Rc::downgrade(shell);
        popover.connect_show(move |popover| {
            if let Some(player) = weak.upgrade() {
                player.prepare_dock_extras();
                player.align_dock_extras(popover);
            }
        });
    }
    let header_height = equalizer_page.spacing();
    let stack = pages.clone();
    let fit = Rc::new(move |popover: &gtk::Popover| {
        let Some(button) = popover.parent() else {
            return;
        };
        let Some(bounds) = button.root().and_then(|root| button.compute_bounds(&root)) else {
            return;
        };
        let natural = |widget: &gtk::Widget| widget.measure(gtk::Orientation::Vertical, -1).1;
        let frame = natural(popover.upcast_ref()) - natural(stack.upcast_ref());
        let (anchored, anchor) = popover.pointing_to();
        let top = bounds.y() as i32 + if extras && anchored { anchor.y() } else { 0 };
        let room = (top - frame - if extras { 40 } else { 0 }).max(1);
        let limit = |scroller: &gtk::ScrolledWindow, height: i32| {
            if scroller.max_content_height() != height {
                scroller.set_max_content_height(height);
            }
        };
        limit(&settings_scroller, room);
        if let Some(timer) = timer_scroller.as_ref() {
            // Leave room for the back button and the page margin.
            limit(timer, (room - 48).max(1));
        }
        limit(&equalizer_scroller,
            (room - natural(equalizer_header.upcast_ref()) - header_height).max(1),
        );
    });
    let on_show = fit.clone();
    popover.connect_show(move |popover| on_show(popover));
    if extras {
        // The dock's coalesced allocation pass owns both anchor and viewport
        // updates; never create a second resize timer for this menu.
        popover.connect_notify_local(Some("pointing-to"), move |popover, _| {
            if popover.is_visible() { fit(popover); }
        });
    }
    let owner = window.products.playback.clone();
    let show_state = move |label: &gtk::Label| {
        let view = owner.equalizer_view(String::new());
        label.set_label(&if view.enabled {
            crate::player::equalizer::equalizer_preset_title(&view.name)
        } else {
            tr("Off")
        });
    };
    show_state(&equalizer_state);
    let weak = Rc::downgrade(window);
    let stack = pages.downgrade();
    let page = equalizer_page.downgrade();
    let remembered = Rc::clone(on_equalizer);
    let open_equalizer = move || {
        let (Some(window), Some(stack), Some(page)) =
            (weak.upgrade(), stack.upgrade(), page.upgrade())
        else {
            return;
        };
        if equalizer_host.first_child().is_none() {
            equalizer_host.append(&crate::player::equalizer::EqualizerSurface::new(&window).root);
        }
        stack.set_visible_child(&page);
        if !extras {
            remembered.set(true);
        }
    };
    if on_equalizer.get() {
        open_equalizer();
    }
    equalizer.connect_activated(move |_| open_equalizer());
    let stack = pages.downgrade();
    let remembered = Rc::clone(on_equalizer);
    equalizer_back.connect_clicked(move |_| {
        if let Some(stack) = stack.upgrade() {
            show_state(&equalizer_state);
            stack.set_visible_child(&settings_page);
            remembered.set(false);
        }
    });
    let device = crate::player::outputs::audio_output_dropdown(window, 180);
    crate::widgets::interactions::keep_parent_grab_for_dropdown(&device);
    audio_output.add_suffix(&device);
    audio_output.set_activatable_widget(Some(&device));
    audio_output.set_sensitive(local_output);
    crate::player::outputs::bind_bit_perfect_row(
        window,
        &device,
        &bit_perfect,
        &bit_perfect_switch,
    );
    bit_perfect.set_sensitive(local_output);
    // Holding an output silences everything else on it: the tip says so beside the switch, and
    // leads to the output's settings.
    bit_perfect_holding.set_label(&rufin_core::settings::presentation::bit_perfect_tip());
    bit_perfect_switch
        .bind_property("visible", &bit_perfect_tip, "visible")
        .sync_create()
        .build();
    bit_perfect_settings.set_markup(&format!(
        "<a href=\"settings\">{}</a>",
        glib::markup_escape_text(&tr("Bit-perfect settings"))
    ));
    let weak = Rc::downgrade(window);
    bit_perfect_settings.connect_activate_link(move |link, _| {
        let Some(shell) = weak.upgrade() else {
            return glib::Propagation::Stop;
        };
        // The tip's popover, then the playback settings around it.
        let mut parent = link.ancestor(gtk::Popover::static_type());
        while let Some(popover) = parent {
            popover
                .downcast_ref::<gtk::Popover>()
                .map(gtk::Popover::popdown);
            parent = popover
                .parent()
                .and_then(|widget| widget.ancestor(gtk::Popover::static_type()));
        }
        crate::preferences::preferences::present_bit_perfect_settings(&shell);
        glib::Propagation::Stop
    });
    // A cast receiver plays each track itself: the crossfade rows are off while casting.
    for row in transition_rows(window, PLAYBACK_SETTINGS_SCALE_WIDTH, false) {
        row.set_sensitive(local_output);
        settings_group.add(&row);
    }
    let (playback_rate, cancel_rate_draft) =
        playback_rate_row_with_draft(shell, playback.playback_rate, PLAYBACK_SETTINGS_SCALE_WIDTH);
    settings_group.add(&playback_rate);
    let preserve_pitch = preserve_pitch_row(shell, playback.preserve_pitch);
    settings_group.add(&preserve_pitch);
    if extras {
        let reset = gtk::Button::with_label(&tr("Reset to defaults"));
        reset.set_halign(gtk::Align::End);
        reset.add_css_class("flat");
        settings_group.set_title(&tr("Playback"));
        settings_group.set_header_suffix(Some(&reset));
        let player = Rc::downgrade(shell);
        crate::widgets::settings::connect_confirmed_reset(&reset, None, move || {
            if let Some(player) = player.upgrade() {
                cancel_rate_draft();
                player.update_playback_settings(reset_quick_playback);
            }
        });
    }
    // Casting or a bit-perfect output leaves speed and pitch off and says why; the equalizer
    // applies to a receiver too.
    let processing = [
        playback_rate.upcast_ref::<gtk::Widget>(),
        preserve_pitch.upcast_ref(),
    ]
    .map(|row| row.downgrade());
    let (group, equalizer) = (settings_group.downgrade(), equalizer.downgrade());
    window
        .settings
        .refresh_while_mapped(&popover, move |settings| {
            let bypassed = local_output
                .then(|| {
                    rufin_core::settings::playback_rows(settings.playback.clone()).processing_off
                })
                .flatten();
            let off = bypassed.clone().or_else(|| {
                (!local_output).then(|| tr("Audio processing is unavailable while casting"))
            });
            if let Some(group) = group.upgrade() {
                group.set_description(off.as_deref());
            }
            if let Some(equalizer) = equalizer.upgrade() {
                equalizer.set_sensitive(bypassed.is_none());
            }
            for row in processing.iter().filter_map(|row| row.upgrade()) {
                row.set_sensitive(off.is_none());
            }
        });

    if !panels {
        return popover;
    }
    let following_interface = Rc::new(Cell::new(false));
    queue.set_active(settings.right_panel.queue_visible);
    let queue_shell = Rc::downgrade(shell);
    let following = Rc::clone(&following_interface);
    queue.connect_active_notify(move |row| {
        if !following.get() && let Some(shell) = queue_shell.upgrade() {
            shell.set_sidebar_queue_visible(row.is_active());
        }
    });
    interface_group.add(&queue);

    lyrics.set_active(settings.lyrics_panel_visible);
    let lyrics_shell = Rc::clone(shell);
    let following = Rc::clone(&following_interface);
    lyrics.connect_active_notify(move |row| {
        if following.get() { return; }
        lyrics_shell.show_media_panels(
            row.is_active(),
            lyrics_shell.right_panel.visualizer_visible.get(),
        );
    });
    interface_group.add(&lyrics);
    visualizer.set_active(settings.visualizer_panel_visible);
    visualizer.set_sensitive(local_output);
    let visualizer_shell = Rc::clone(shell);
    let following = Rc::clone(&following_interface);
    visualizer.connect_active_notify(move |row| {
        if following.get() { return; }
        visualizer_shell
            .show_media_panels(visualizer_shell.lyrics.panel_visible.get(), row.is_active());
    });
    interface_group.add(&visualizer);
    combine.set_active(settings.right_panel.combined);
    let weak = Rc::downgrade(shell);
    let following = Rc::clone(&following_interface);
    combine.connect_active_notify(move |row| {
        if !following.get() && let Some(shell) = weak.upgrade() {
            shell.set_right_panel_combined(row.is_active());
        }
    });
    interface_group.add(&combine);
    // A video plays in the sidebar while videos are offered at all.
    video.set_visible(playback.show_video);
    video.set_active(playback.video_in_sidebar);
    let weak = Rc::downgrade(shell);
    let following = Rc::clone(&following_interface);
    video.connect_active_notify(move |row| {
        if following.get() { return; }
        let Some(player) = weak.upgrade() else {
            return;
        };
        let Some(shell) = player.shell() else {
            return;
        };
        let on = row.is_active();
        shell
            .settings
            .update_app_settings("video in sidebar", |settings| {
                let changed = settings.playback.video_in_sidebar != on;
                settings.playback.video_in_sidebar = on;
                changed
            });
        player.sync_picture();
    });
    interface_group.add(&video);
    if extras {
        let artist_motion = crate::preferences::preferences::artist_motion_row(window);
        interface_group.add(&artist_motion);
        let reset = gtk::Button::with_label(&tr("Reset to defaults"));
        reset.set_halign(gtk::Align::End);
        reset.add_css_class("flat");
        interface_group.set_title(&tr("Interface"));
        interface_group.set_header_suffix(Some(&reset));
        let weak = Rc::downgrade(shell);
        crate::widgets::settings::connect_confirmed_reset(&reset, None, move || {
            if let Some(player) = weak.upgrade() {
                reset_quick_interface(&player);
            }
        });
    }
    let rows = [&queue, &lyrics, &visualizer, &combine, &video]
        .map(|row| row.downgrade());
    window.settings.refresh_while_mapped(&popover, move |settings| {
        let values = [
            settings.right_panel.queue_visible,
            settings.lyrics_panel_visible,
            settings.visualizer_panel_visible,
            settings.right_panel.combined,
            settings.playback.video_in_sidebar,
        ];
        following_interface.set(true);
        for (row, value) in rows.iter().zip(values) {
            if let Some(row) = row.upgrade() {
                row.set_active(value);
            }
        }
        if let Some(video) = rows[4].upgrade() {
            video.set_visible(settings.playback.show_video);
        }
        following_interface.set(false);
    });
    popover
}

/// One settings surface, three views of its existing rows. Non-dock popovers
/// keep the original flat layout; no second device selector or EQ engine.
fn install_quick_settings_tabs(
    content: &gtk::Box,
    playback: &adw::PreferencesGroup,
    audio: &adw::PreferencesGroup,
    interface: &adw::PreferencesGroup,
) {
    content.remove(playback);
    let tabs = gtk::Stack::builder().vhomogeneous(false).build();
    tabs.add_titled(playback, Some("playback"), &tr("Playback"));
    tabs.add_titled(audio, Some("audio"), &tr("Audio"));
    tabs.add_titled(interface, Some("interface"), &tr("Interface"));
    let switcher = gtk::StackSwitcher::new();
    switcher.set_stack(Some(&tabs));
    switcher.set_halign(gtk::Align::Center);
    content.append(&switcher);
    content.append(&tabs);
}

/// Only the five visible playback preferences, never the selected output,
/// bit-perfect setup, normalization, volume, presets or video settings.
fn reset_quick_playback(settings: &mut playback::PlaybackSettings) {
    let defaults = playback::PlaybackSettings::default();
    settings.transition_mode = defaults.transition_mode;
    settings.crossfade_seconds = defaults.crossfade_seconds;
    settings.skip_silence_between_tracks = defaults.skip_silence_between_tracks;
    settings.playback_rate = defaults.playback_rate;
    settings.preserve_pitch = defaults.preserve_pitch;
}

/// Restore only the preferences exposed by the Interface tab, through the
/// existing panel actions. Leave widths, panel order, photos and playlists alone.
fn reset_quick_interface(player: &Rc<PlayerUi>) {
    let Some(window) = player.shell() else { return };
    let defaults = rufin_core::settings::app::Settings::default();
    let current = window.settings.current.borrow().clone();
    if current.right_panel.queue_visible != defaults.right_panel.queue_visible {
        player.set_sidebar_queue_visible(defaults.right_panel.queue_visible);
    }
    if current.lyrics_panel_visible != defaults.lyrics_panel_visible
        || current.visualizer_panel_visible != defaults.visualizer_panel_visible
    {
        player.show_media_panels(defaults.lyrics_panel_visible, defaults.visualizer_panel_visible);
    }
    if current.right_panel.combined != defaults.right_panel.combined {
        player.set_right_panel_combined(defaults.right_panel.combined);
    }
    if current.playback.video_in_sidebar != defaults.playback.video_in_sidebar {
        player.update_playback_settings(|settings| {
            settings.video_in_sidebar = defaults.playback.video_in_sidebar;
        });
        player.sync_picture();
    }
    if window.settings.set_app_setting(
        "FREEQUENCY artist motion",
        defaults.appearance.freequency_artist_motion,
        |settings| &mut settings.appearance.freequency_artist_motion,
    ).is_some() {
        player.reload_freequency_artist();
        window.refresh_mounted_catalog();
    }
}

/// Add a real Extras landing page to the existing settings surface, and
/// borrow the single timer editor only while its subpage is in use.
fn install_dock_extras(
    player: &Rc<PlayerUi>,
    popover: &gtk::Popover,
    pages: &gtk::Stack,
    settings_page: &gtk::ScrolledWindow,
    settings_content: &gtk::Box,
) -> gtk::ScrolledWindow {
    let home = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .css_classes(["boxed-list"])
        .build();
    let row = |title: &str, icon: &str| {
        let row = adw::ActionRow::builder().title(title).activatable(true).build();
        row.add_prefix(&gtk::Image::from_icon_name(icon));
        row.add_suffix(&gtk::Image::from_icon_name("rufin-go-next-symbolic"));
        home.append(&row);
        row
    };
    let timer_row = row(&tr("Sleep timer"), "rufin-sleep-timer-symbolic");
    let settings_row = row(&tr("Quick settings"), "rufin-mixer-sliders-symbolic");
    pages.add_child(&home);

    let back_button = || {
        let button = gtk::Button::with_label(&tr("Back"));
        button.add_css_class("flat");
        button.set_halign(gtk::Align::Start);
        button
    };
    let settings_back = back_button();
    settings_content.prepend(&settings_back);

    let timer_page = gtk::Box::new(gtk::Orientation::Vertical, 6);
    timer_page.add_css_class("playback-settings-page");
    let timer_back = back_button();
    timer_page.append(&timer_back);
    let timer_host = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let timer_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .propagate_natural_height(true)
        .child(&timer_host)
        .build();
    timer_page.append(&timer_scroll);
    pages.add_child(&timer_page);

    let timer = &player.views.player_controls.sleep_timer;
    let (stack, page, host, control) = (
        pages.downgrade(), timer_page.downgrade(), timer_host.downgrade(), Rc::downgrade(timer),
    );
    timer_row.connect_activated(move |_| {
        if let (Some(stack), Some(page), Some(host), Some(control)) =
            (stack.upgrade(), page.upgrade(), host.upgrade(), control.upgrade())
        {
            control.lend_editor(&host);
            stack.set_visible_child(&page);
        }
    });
    let (stack, page) = (pages.downgrade(), settings_page.downgrade());
    settings_row.connect_activated(move |_| {
        if let (Some(stack), Some(page)) = (stack.upgrade(), page.upgrade()) {
            stack.set_visible_child(&page);
        }
    });

    let (stack, landing, host, control) = (
        pages.downgrade(), home.downgrade(), timer_host.downgrade(), Rc::downgrade(timer),
    );
    let restore = move || {
        if let (Some(host), Some(control)) = (host.upgrade(), control.upgrade()) {
            control.restore_from_extras(&host);
        }
        if let (Some(stack), Some(landing)) = (stack.upgrade(), landing.upgrade()) {
            stack.set_visible_child(&landing);
        }
    };
    let back = restore.clone();
    timer_back.connect_clicked(move |_| back());
    let back = restore.clone();
    settings_back.connect_clicked(move |_| back());
    let closed = restore.clone();
    popover.connect_closed(move |_| closed());
    // Also restore when the old layout disappears or the popup is replaced.
    popover.connect_unmap(move |_| restore());
    pages.set_visible_child(&home);
    timer_scroll
}

const TRANSITION_MODES: [PlaybackTransitionMode; 3] = [
    PlaybackTransitionMode::Off,
    PlaybackTransitionMode::Fixed,
    PlaybackTransitionMode::Adaptive,
];

/// The crossfade behavior choice with its tip, the options it reveals and the silence switch,
/// in the order a group shows them. The choice and what shows under it follow every writer's
/// commit. The same-album switch is among the options only where `same_album` asks for it:
/// the player's settings leave it to Preferences.
pub fn transition_rows(
    shell: &Rc<crate::shell::shell::Shell>,
    scale_width: i32,
    same_album: bool,
) -> [adw::PreferencesRow; 3] {
    let resource = "player/transition_settings.ui";
    let builder = crate::ui_resource::builder(resource);
    crate::objects!(builder, resource, {
        mode: adw::ActionRow,
        tip_button: gtk::MenuButton,
        tip: gtk::Label,
        options: adw::PreferencesRow,
        revealer: gtk::Revealer,
        rows: gtk::ListBox,
        skip_same_album: adw::SwitchRow,
        silence: adw::PreferencesRow,
        silence_revealer: gtk::Revealer,
        skip_silence: adw::SwitchRow,
    });
    let settings = shell.settings.current.borrow().playback.clone();
    let index = |mode| {
        TRANSITION_MODES
            .iter()
            .position(|shown| *shown == mode)
            .unwrap_or(0)
    };
    let texts = rufin_core::settings::transition_texts(settings.transition_mode);
    mode.set_title(&texts.title);
    tip_button.set_tooltip_text(Some(&texts.tip_label));
    tip_button.update_property(&[gtk::accessible::Property::Label(&texts.tip_label)]);
    let about = (texts.tip.iter())
        .map(|behavior| {
            format!(
                "<b>{}</b>\n{}",
                glib::markup_escape_text(&behavior.name),
                glib::markup_escape_text(&behavior.text)
            )
        })
        .chain([glib::markup_escape_text(&texts.tip_note).to_string()])
        .collect::<Vec<_>>();
    tip.set_markup(&about.join("\n\n"));
    let titles = [texts.off, texts.fixed, texts.adaptive];
    let (choice, buttons) =
        selection_buttons_unconnected(&titles, &titles, index(settings.transition_mode) as u32);
    mode.add_suffix(&choice);
    let seconds = crossfade_duration_row(&shell.player_ui, settings.crossfade_seconds, scale_width);
    rows.prepend(&seconds);
    if same_album {
        skip_same_album.set_active(settings.skip_same_album_crossfade);
        let weak = Rc::downgrade(&shell.player_ui);
        skip_same_album.connect_active_notify(move |row| {
            if let Some(shell) = weak.upgrade() {
                shell.update_playback_settings(|settings| {
                    settings.skip_same_album_crossfade = row.is_active()
                });
            }
        });
    } else {
        rows.remove(&skip_same_album);
    }
    skip_silence.set_title(&texts.skip_silence_title);
    skip_silence.set_subtitle(&texts.skip_silence_subtitle);
    skip_silence.set_active(settings.skip_silence_between_tracks);
    let weak = Rc::downgrade(&shell.player_ui);
    let following_silence = Rc::new(Cell::new(false));
    let following = Rc::clone(&following_silence);
    skip_silence.connect_active_notify(move |row| {
        if !following.get() && let Some(shell) = weak.upgrade() {
            shell.update_playback_settings(|settings| {
                settings.skip_silence_between_tracks = row.is_active()
            });
        }
    });
    let silence_row = skip_silence.downgrade();
    shell.settings.refresh_while_mapped(&mode, move |settings| {
        if let Some(row) = silence_row.upgrade() {
            following_silence.set(true);
            row.set_active(settings.playback.skip_silence_between_tracks);
            following_silence.set(false);
        }
    });
    // The options and the silence switch slide in and out together, so a behavior that swaps
    // them moves the rows under them once. Each leaves the list when it has slid away.
    let visible = rufin_core::settings::playback_rows(settings.clone());
    let sliding = [
        (&options, &revealer, visible.crossfade),
        (&silence, &silence_revealer, visible.skip_silence),
    ];
    for (row, revealer, shown) in sliding {
        let weak = row.downgrade();
        revealer.connect_child_revealed_notify(move |revealer| {
            if !revealer.reveals_child()
                && !revealer.is_child_revealed()
                && let Some(row) = weak.upgrade()
            {
                row.set_visible(false);
            }
        });
        row.set_visible(shown);
    }

    // Set while the buttons take the committed behavior, which is no choice of the user's.
    let following = Rc::new(Cell::new(false));
    let shown = (buttons.iter())
        .map(gtk::prelude::ObjectExt::downgrade)
        .collect::<Vec<_>>();
    let follows = Rc::clone(&following);
    let seconds = seconds.downgrade();
    let sliding = sliding.map(|(row, revealer, _)| (row.downgrade(), revealer.downgrade()));
    let show = move |playback: &playback::PlaybackSettings| {
        let chosen = playback.transition_mode;
        let texts = rufin_core::settings::transition_texts(chosen);
        let rows = rufin_core::settings::playback_rows(playback.clone());
        follows.set(true);
        if let Some(button) = shown[index(chosen)].upgrade() {
            button.set_active(true);
        }
        follows.set(false);
        // The seconds keep their title while they slide away.
        if rows.crossfade
            && let Some(seconds) = seconds.upgrade()
        {
            seconds.set_title(&texts.seconds_title);
        }
        for ((row, revealer), shown) in sliding.iter().zip([rows.crossfade, rows.skip_silence]) {
            if let (Some(row), Some(revealer)) = (row.upgrade(), revealer.upgrade()) {
                if shown {
                    row.set_visible(true);
                }
                revealer.set_reveal_child(shown);
            }
        }
    };
    show(&settings);
    shell
        .settings
        .refresh_while_mapped(&mode, move |settings| show(&settings.playback));
    for (choice, button) in TRANSITION_MODES.into_iter().zip(&buttons) {
        let (weak, follows) = (Rc::downgrade(shell), Rc::clone(&following));
        button.connect_toggled(move |button| {
            if button.is_active()
                && !follows.get()
                && let Some(shell) = weak.upgrade()
            {
                choose_transition_mode(&shell, choice, button);
            }
        });
    }
    [mode.upcast(), options, silence]
}

/// Saves the crossfade behavior the user chose. Adaptive fits each overlap to what audio
/// analysis measured: chosen while analysis is off, it stays chosen and the dialog that turns
/// analysis on follows.
pub fn choose_transition_mode(
    shell: &Rc<crate::shell::shell::Shell>,
    mode: PlaybackTransitionMode,
    parent: &impl IsA<gtk::Widget>,
) {
    let chosen = shell.settings.current.borrow().playback.transition_mode != mode;
    shell
        .player_ui
        .update_playback_settings(|settings| settings.transition_mode = mode);
    if chosen && mode == PlaybackTransitionMode::Adaptive {
        shell.settings.with_analysis(parent, || {});
    }
}

/// A crossfade behavior under the setting's name, as its shortcut and the toast it shows
/// name it.
pub fn transition_mode_label(mode: PlaybackTransitionMode) -> String {
    let texts = rufin_core::settings::transition_texts(mode);
    let choice = match mode {
        PlaybackTransitionMode::Off => texts.off,
        PlaybackTransitionMode::Fixed => texts.fixed,
        PlaybackTransitionMode::Adaptive => texts.adaptive,
    };
    format!("{}: {choice}", texts.title)
}

fn crossfade_duration_row(
    shell: &Rc<PlayerUi>,
    initial_seconds: u8,
    scale_width: i32,
) -> adw::ActionRow {
    let row = adw::ActionRow::new();
    let scale = gtk::Scale::with_range(
        gtk::Orientation::Horizontal,
        f64::from(MIN_CROSSFADE_SECONDS),
        f64::from(MAX_CROSSFADE_SECONDS),
        1.0,
    );
    scale.add_css_class("playback-setting-scale");
    install_scale_scroll_forwarding(&scale);
    scale.set_width_request(scale_width);
    scale.set_valign(gtk::Align::Center);
    install_sliding_value_bubble(&scale, |seconds| format!("{seconds:.0}"));
    for mark in CROSSFADE_MARKS {
        scale.add_mark(mark, gtk::PositionType::Bottom, Some(&mark.to_string()));
    }
    scale.set_value(f64::from(initial_seconds));
    let crossfade_shell = Rc::clone(shell);
    let following = Rc::new(Cell::new(false));
    let guard = Rc::clone(&following);
    scale.connect_value_changed(move |scale| {
        if guard.get() { return; }
        let seconds = scale.value().round() as u8;
        crossfade_shell.update_playback_settings(|settings| settings.crossfade_seconds = seconds);
    });
    row.add_suffix(&scale);
    install_value_reset(
        &scale,
        &scale.adjustment(),
        f64::from(DEFAULT_CROSSFADE_SECONDS),
    );
    row.set_activatable_widget(Some(&scale));
    if let Some(window) = shell.shell() {
        let shown = scale.downgrade();
        window.settings.refresh_while_mapped(&row, move |settings| {
            if let Some(scale) = shown.upgrade() {
                following.set(true);
                scale.set_value(f64::from(settings.playback.crossfade_seconds));
                following.set(false);
            }
        });
    }
    row
}

pub fn playback_rate_row(
    shell: &Rc<PlayerUi>,
    initial_rate: f64,
    scale_width: i32,
) -> adw::ActionRow {
    playback_rate_row_with_draft(shell, initial_rate, scale_width).0
}

fn playback_rate_row_with_draft(
    shell: &Rc<PlayerUi>,
    initial_rate: f64,
    scale_width: i32,
) -> (adw::ActionRow, Rc<dyn Fn()>) {
    let title_text = tr(PLAYBACK_SPEED_TITLE);
    let row = adw::ActionRow::builder().title(&title_text).build();
    let scale = gtk::Scale::with_range(
        gtk::Orientation::Horizontal,
        MIN_PLAYBACK_RATE,
        MAX_PLAYBACK_RATE,
        0.05,
    );
    scale.add_css_class("playback-setting-scale");
    install_scale_scroll_forwarding(&scale);
    scale.set_width_request(scale_width);
    install_sliding_value_bubble(&scale, playback_rate_value);
    for mark in PLAYBACK_RATE_MARKS {
        scale.add_mark(mark, gtk::PositionType::Bottom, Some(&mark.to_string()));
    }
    scale.set_value(initial_rate);
    scale.update_property(&[gtk::accessible::Property::Label(&title_text)]);
    row.add_suffix(&scale);
    install_value_reset(&scale, &scale.adjustment(), DEFAULT_PLAYBACK_RATE);
    row.set_activatable_widget(Some(&scale));

    let pending_rate = Rc::new(RefCell::new(None::<glib::SourceId>));
    let following = Rc::new(Cell::new(false));
    let rate_committed = Rc::new(Cell::new(initial_rate));
    let speed_shell = Rc::clone(shell);
    let pending_rate_for_change = Rc::clone(&pending_rate);
    let guard = Rc::clone(&following);
    let committed = Rc::clone(&rate_committed);
    scale.connect_value_changed(move |scale| {
        if guard.get() { return; }
        let rate = scale.value();
        if let Some(source) = pending_rate_for_change.borrow_mut().take() {
            source.remove();
        }
        let Some(window) = speed_shell.shell() else { return };
        let base = window.settings.current.borrow().playback.playback_rate;
        let commit_shell = Rc::clone(&speed_shell);
        let commit_source = Rc::clone(&pending_rate_for_change);
        let committed = Rc::clone(&committed);
        let source = glib::timeout_add_local_once(PLAYBACK_RATE_COMMIT_DELAY, move || {
            commit_source.borrow_mut().take();
            // Do not overwrite a rate committed by another editor since this
            // gesture. An explicit reset also cancels this local draft.
            commit_shell.update_playback_settings(|settings| {
                apply_rate_draft(settings, base, rate);
            });
            if let Some(window) = commit_shell.shell() {
                committed.set(window.settings.current.borrow().playback.playback_rate);
            }
        });
        pending_rate_for_change.borrow_mut().replace(source);
    });
    if let Some(window) = shell.shell() {
        let shown = scale.downgrade();
        let pending = Rc::clone(&pending_rate);
        let guard = Rc::clone(&following);
        let committed = Rc::clone(&rate_committed);
        window.settings.refresh_while_mapped(&row, move |settings| {
            let rate = settings.playback.playback_rate;
            if let Some(scale) = shown.upgrade() {
                let changed = committed.replace(rate) != rate;
                if changed || pending.borrow().is_none() {
                    if let Some(source) = pending.borrow_mut().take() {
                        source.remove();
                    }
                    guard.set(true);
                    scale.set_value(rate);
                    guard.set(false);
                }
            }
        });
    }
    let shown = scale.downgrade();
    let cancel = move || {
        if let Some(source) = pending_rate.borrow_mut().take() {
            source.remove();
        }
        if let Some(scale) = shown.upgrade() {
            following.set(true);
            // The confirmed reset writes the new value separately. If the
            // write fails, keep the last committed value rather than fake it.
            scale.set_value(rate_committed.get());
            following.set(false);
        }
    };
    (row, Rc::new(cancel))
}

fn apply_rate_draft(settings: &mut playback::PlaybackSettings, base: f64, rate: f64) {
    if settings.playback_rate == base {
        settings.playback_rate = rate;
    }
}

pub fn preserve_pitch_row(shell: &Rc<PlayerUi>, active: bool) -> adw::SwitchRow {
    let row = adw::SwitchRow::builder()
        .title(tr(PRESERVE_PITCH_TITLE))
        .active(active)
        .build();
    let pitch_shell = Rc::clone(shell);
    let following = Rc::new(Cell::new(false));
    let guard = Rc::clone(&following);
    row.connect_active_notify(move |row| {
        if guard.get() { return; }
        pitch_shell.update_playback_settings(|settings| {
            settings.preserve_pitch = row.is_active();
        });
    });
    if let Some(window) = shell.shell() {
        let shown = row.downgrade();
        window.settings.refresh_while_mapped(&row, move |settings| {
            if let Some(row) = shown.upgrade() {
                following.set(true);
                row.set_active(settings.playback.preserve_pitch);
                following.set(false);
            }
        });
    }
    row
}

fn playback_rate_value(rate: f64) -> String {
    let mut value = format!("{rate:.2}");
    while value.ends_with('0') {
        value.pop();
    }
    if value.ends_with('.') {
        value.push('0');
    }
    format!("{value} x")
}

#[cfg(test)]
mod tests {
    use super::{apply_rate_draft, playback_rate_value, reset_quick_playback};

    #[test]
    fn freequency_quick_settings_reset_is_scoped_to_visible_playback_fields() {
        let defaults = playback::PlaybackSettings::default();
        let mut settings = defaults.clone();
        settings.transition_mode = playback::PlaybackTransitionMode::Fixed;
        settings.crossfade_seconds = 9;
        settings.skip_silence_between_tracks = true;
        settings.playback_rate = 1.5;
        settings.preserve_pitch = false;
        settings.audio_output = Some("example-output".into());
        settings.bit_perfect_outputs.push("example-output".into());
        settings.video_in_sidebar = true;
        settings.skip_same_album_crossfade = true;
        let mut expected = settings.clone();
        expected.transition_mode = defaults.transition_mode;
        expected.crossfade_seconds = defaults.crossfade_seconds;
        expected.skip_silence_between_tracks = defaults.skip_silence_between_tracks;
        expected.playback_rate = defaults.playback_rate;
        expected.preserve_pitch = defaults.preserve_pitch;
        reset_quick_playback(&mut settings);
        assert_eq!(settings, expected);
    }

    #[test]
    fn freequency_quick_settings_rate_draft_respects_newer_commits() {
        let mut settings = playback::PlaybackSettings::default();
        settings.playback_rate = 1.0;
        apply_rate_draft(&mut settings, 1.0, 1.5);
        assert_eq!(settings.playback_rate, 1.5);
        apply_rate_draft(&mut settings, 1.0, 0.75);
        assert_eq!(settings.playback_rate, 1.5);
        apply_rate_draft(&mut settings, 1.5, 1.0);
        assert_eq!(settings.playback_rate, 1.0);
    }

    #[test]
    fn playback_rate_value_keeps_a_clear_multiplier() {
        assert_eq!(playback_rate_value(0.5), "0.5 x");
        assert_eq!(playback_rate_value(1.0), "1.0 x");
        assert_eq!(playback_rate_value(1.25), "1.25 x");
        assert_eq!(playback_rate_value(2.0), "2.0 x");
    }
}

use playback::VolumeScale;
pub fn volume_scale_index(scale: VolumeScale) -> u32 {
    match scale {
        VolumeScale::Perceptual => 0,
        VolumeScale::Linear => 1,
    }
}
pub fn volume_scale_from_index(index: u32) -> VolumeScale {
    match index {
        1 => VolumeScale::Linear,
        _ => VolumeScale::Perceptual,
    }
}
