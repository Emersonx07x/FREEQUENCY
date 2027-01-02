use std::rc::Rc;

use adw::prelude::*;
use rufin_core::settings::layout::ConnectShortcuts;

use super::Shell;

pub(crate) struct Topbar {
    pub window_content: gtk::Box,
    pub content_host: adw::Bin,
    pub header: gtk::HeaderBar,
    /// The fullscreen player's background behind the header.
    pub backdrop: crate::player::fullscreen_background::FullscreenBackground,
    /// Where the query is typed: the command center's entry.
    pub search: gtk::SearchEntry,
    command_center: std::cell::RefCell<Option<Rc<super::command_center::CommandCenter>>>,
    /// The header's field, which shows the query and opens the command center.
    search_host: gtk::Overlay,
    search_field: gtk::Button,
    search_label: gtk::Label,
    search_shortcut: adw::ShortcutLabel,
    pub menu: gtk::MenuButton,
    fullscreen_toggle: gtk::Button,
    #[cfg(target_os = "windows")]
    minimize_window: gtk::Button,
    #[cfg(target_os = "windows")]
    close_window: gtk::Button,
    navigation: gtk::Box,
    /// Holds the fullscreen player's own buttons, ahead of the library's.
    player_host: gtk::Box,
    back: gtk::Button,
    forward: gtk::Button,
    home: gtk::Button,
    actions: gtk::Box,
    source: gtk::MenuButton,
    controller: gtk::MenuButton,
    rooms: gtk::MenuButton,
    room_offer: std::cell::RefCell<Option<Box<dyn Fn(&str)>>>,
    pinned_targets: gtk::Box,
    connect_menu: gtk::MenuButton,
    connect_rows: [adw::ActionRow; 3],
    connect_hosts: [gtk::Box; 3],
    lastfm_row: adw::ActionRow,
    discord_row: adw::ActionRow,
    integration_menus: [gtk::MenuButton; 2],
    private_row: adw::SwitchRow,
    offline_row: adw::SwitchRow,
    connect_policy: std::cell::Cell<(bool, bool)>,
    effective_shortcuts: std::cell::Cell<Option<ConnectShortcuts>>,
    pub casting_host: gtk::Box,
    mini_title: adw::WindowTitle,
    /// Stands in for the title while the fullscreen player shows what is playing itself.
    no_title: gtk::Box,
    mini: std::cell::Cell<bool>,
    narrow: std::cell::Cell<bool>,
    /// Whether the fullscreen player is open, and whether the header names what is playing.
    player: std::cell::Cell<(bool, bool)>,
}

impl Topbar {
    pub fn contains_search_focus(&self, focus: &gtk::Widget) -> bool {
        (self.command_center.borrow().as_ref()).is_some_and(|center| center.contains(focus))
    }

    /// Opens the command center: over the header's field, or in the middle of the window where
    /// the header shows none. The mini player has no room for it.
    pub fn open_command_center(&self, at_field: bool) {
        use super::command_center::Anchor;
        if self.mini.get() {
            return;
        }
        let field = self.header.title_widget().as_ref() == Some(self.search_host.upcast_ref());
        let center = self.command_center.borrow().clone();
        if let Some(center) = center {
            center.open(if at_field && field {
                Anchor::Field
            } else {
                Anchor::Middle
            });
        }
    }

    pub fn allocate_search_popup(&self) {
        if let Some(popup) = self.command_center.borrow().as_ref() {
            popup.present();
        }
    }

    pub fn close_search_popup(&self) {
        if let Some(popup) = self.command_center.borrow().as_ref() {
            popup.close();
        }
    }

    /// Marks the source button while the selected source's server does not answer, and shows
    /// the offline icon, its tooltip saying why, while pages keep to what plays here.
    pub fn set_source_state(&self, unreachable: bool, offline: Option<&String>) {
        if unreachable {
            self.source.add_css_class("source-unreachable");
        } else {
            self.source.remove_css_class("source-unreachable");
        }
        self.source.set_icon_name(if offline.is_some() {
            "rufin-airplane-mode-symbolic"
        } else {
            "rufin-library-symbolic"
        });
        let tooltip = match offline {
            Some(label) => label.clone(),
            None if unreachable => localization::tr("Server is unreachable"),
            None => localization::tr("Select Source"),
        };
        self.source.set_tooltip_text(Some(&tooltip));
    }

    pub fn refresh_lyrics_cache_prompt(&self) {
        if let Some(popup) = self.command_center.borrow().as_ref() {
            popup.refresh_cache_prompt();
        }
    }

    pub fn refresh_search_playback(
        &self,
        current: Option<&crate::widgets::mounted_route::RouteCurrentTrack>,
    ) {
        if let Some(popup) = self.command_center.borrow().as_ref() {
            popup.refresh_playback(current);
        }
    }

    pub fn new() -> Self {
        let resource = "shell/topbar.ui";
        let builder = crate::ui_resource::builder(resource);
        crate::objects!(builder, resource, {
            window_content: gtk::Box,
            content_host: adw::Bin,
            header: gtk::HeaderBar,
            search_host: gtk::Overlay,
            search_field: gtk::Button,
            search_label: gtk::Label,
            search_shortcut: adw::ShortcutLabel,
            menu: gtk::MenuButton,
            fullscreen_toggle: gtk::Button,
            minimize_window: gtk::Button,
            close_window: gtk::Button,
            navigation: gtk::Box,
            player_host: gtk::Box,
            back: gtk::Button,
            forward: gtk::Button,
            home: gtk::Button,
            actions: gtk::Box,
            source: gtk::MenuButton,
            controller: gtk::MenuButton,
            rooms: gtk::MenuButton,
            pinned_targets: gtk::Box,
            connect_menu: gtk::MenuButton,
            casting_host: gtk::Box,
            mini_title: adw::WindowTitle,
        });
        // Only Windows replaces the native title buttons; other platforms keep
        // the original fullscreen shortcut and system controls.
        #[cfg(target_os = "windows")]
        {
            header.set_show_title_buttons(false);
            minimize_window.set_visible(true);
            close_window.set_visible(true);
            fullscreen_toggle.set_sensitive(true);
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = (minimize_window, close_window);
            fullscreen_toggle.set_action_name(Some("win.toggle-fullscreen"));
        }
        // The field asks for its usual width and gives way as the header narrows.
        search_host.set_child(None::<&gtk::Widget>);
        search_host.set_child(Some(&crate::widgets::layout::preferred_width_owner(
            &search_field,
            324,
        )));
        let search = gtk::SearchEntry::new();
        search.set_placeholder_text(Some(&localization::tr("Search")));
        search.update_property(&[gtk::accessible::Property::Label(&localization::tr(
            "Search",
        ))]);
        crate::widgets::controls::configure_search_entry(&search);
        window_content.remove(&header);
        let backdrop = crate::player::fullscreen_background::FullscreenBackground::new();
        backdrop.set_visible(false);
        let header_layers = gtk::Overlay::new();
        header_layers.set_child(Some(&backdrop));
        header_layers.add_overlay(&header);
        header_layers.set_measure_overlay(&header, true);
        // The header, free to be narrower than its current buttons while the window shrinks.
        let titlebar = super::layout::ShellAllocationOwner::new(&header_layers);
        titlebar.set_vexpand(false);
        titlebar.set_minimum_size(Some(0), None);
        window_content.prepend(&titlebar);
        // Group the actual existing controls, not proxies or additional
        // connection services. The individual popup is opened only on demand.
        let connect_popover = gtk::Popover::new();
        connect_popover.add_css_class("freequency-connect-popover");
        connect_popover.set_position(gtk::PositionType::Bottom);
        connect_popover.connect_show(crate::widgets::interactions::align_popup_in_window);
        let list = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .css_classes(["boxed-list"])
            .width_request(238)
            .build();
        let connect_rows = [
            adw::ActionRow::builder().title(localization::tr("Remote controller")).build(),
            adw::ActionRow::builder().title(localization::tr("Casting")).build(),
            adw::ActionRow::builder().title(localization::tr("Shared rooms")).build(),
        ];
        let connect_hosts = std::array::from_fn(|index| {
            connect_rows[index].add_prefix(&gtk::Image::from_icon_name(
                ["rufin-phonelink-symbolic", "rufin-video-display-symbolic", "rufin-people-symbolic"][index]));
            let host = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            host.set_valign(gtk::Align::Center);
            connect_rows[index].add_suffix(&host);
            list.append(&connect_rows[index]);
            host
        });
        let integration_row = |title: &str, icon: &str| {
            let row = adw::ActionRow::builder().title(title).activatable(true).build();
            let menu = gtk::MenuButton::new();
            menu.set_icon_name("rufin-go-next-symbolic");
            menu.set_valign(gtk::Align::Center);
            menu.add_css_class("flat");
            menu.set_tooltip_text(Some(title));
            row.add_suffix(&menu);
            row.add_prefix(&gtk::Image::from_icon_name(icon));
            list.append(&row);
            let weak = menu.downgrade();
            row.connect_activated(move |_| {
                if let Some(menu) = weak.upgrade() { menu.popup(); }
            });
            (row, menu)
        };
        let (lastfm_row, lastfm_menu) = integration_row("Last.fm", "app.rufin.rufin.external.lastfm");
        let (discord_row, discord_menu) = integration_row("Discord", "rufin-people-symbolic");
        let private_row = adw::SwitchRow::builder().title(localization::tr("Private mode")).build();
        private_row.add_prefix(&gtk::Image::from_icon_name("rufin-system-lock-screen-symbolic"));
        private_row.set_tooltip_text(Some(&localization::tr("Private mode stops new listening history and external activity or metadata lookups.")));
        let offline_row = adw::SwitchRow::builder().title(localization::tr("Offline")).build();
        offline_row.add_prefix(&gtk::Image::from_icon_name("rufin-airplane-mode-symbolic"));
        offline_row.set_tooltip_text(Some(&localization::tr("Offline keeps local history and suspends external activity; offline listens are not sent later.")));
        list.append(&private_row);
        list.append(&offline_row);
        connect_popover.set_child(Some(&list));
        connect_menu.set_popover(Some(&connect_popover));
        Self {
            window_content,
            content_host,
            header,
            backdrop,
            search,
            command_center: std::cell::RefCell::new(None),
            search_host,
            search_field,
            search_label,
            search_shortcut,
            menu,
            fullscreen_toggle,
            #[cfg(target_os = "windows")]
            minimize_window,
            #[cfg(target_os = "windows")]
            close_window,
            navigation,
            player_host,
            back,
            forward,
            home,
            actions,
            source,
            controller,
            rooms,
            room_offer: std::cell::RefCell::new(None),
            pinned_targets,
            connect_menu,
            connect_rows,
            connect_hosts,
            lastfm_row,
            discord_row,
            integration_menus: [lastfm_menu, discord_menu],
            private_row,
            offline_row,
            connect_policy: std::cell::Cell::new((false, false)),
            effective_shortcuts: std::cell::Cell::new(None),
            casting_host,
            mini_title,
            no_title: gtk::Box::new(gtk::Orientation::Horizontal, 0),
            mini: std::cell::Cell::new(false),
            narrow: std::cell::Cell::new(false),
            player: std::cell::Cell::new((false, false)),
        }
    }

    /// An invite link was opened: the app asks whether to join its room.
    pub fn offer_room(&self, invite: &str) {
        if let Some(offer) = self.room_offer.borrow().as_ref() {
            offer(invite);
        }
    }

    /// What the mini player shows in place of search.
    pub fn set_now_playing(&self, title: &str, artist: &str) {
        self.mini_title.set_title(title);
        self.mini_title.set_subtitle(artist);
    }

    /// Group all shortcuts in narrow/mini layouts without changing their saved
    /// visibility. The single Connect button stays in the header even in mini.
    pub fn apply_window_size(
        &self,
        narrow: bool,
        mini: bool,
        playback_targets_host: &gtk::Box,
        shortcuts: ConnectShortcuts,
    ) {
        if narrow {
            self.header.add_css_class("narrow");
        } else {
            self.header.remove_css_class("narrow");
        }
        self.narrow.set(narrow);
        self.mini.set(mini);
        playback_targets_host.set_visible(false);
        self.apply_connection_shortcuts(shortcuts);
        self.sync_mode();
    }

    fn cast_button(&self) -> Option<gtk::Button> {
        self.casting_host.first_child()?.downcast().ok()
    }

    /// Popdowns precede reparenting. In particular the cast popup owns discovery
    /// work that its existing closed handler cancels.
    fn close_connection_popups(&self) {
        for button in [&self.controller, &self.rooms, &self.integration_menus[0], &self.integration_menus[1]] {
            if button.popover().is_some_and(|popover| popover.is_visible()) {
                button.popdown();
            }
        }
        if let Some(button) = self.cast_button() {
            let mut child = button.first_child();
            while let Some(current) = child {
                child = current.next_sibling();
                if let Ok(popover) = current.downcast::<gtk::Popover>() {
                    popover.popdown();
                }
            }
        }
        if self.connect_menu.popover().is_some_and(|popover| popover.is_visible()) {
            self.connect_menu.popdown();
        }
    }

    fn apply_connection_shortcuts(&self, saved: ConnectShortcuts) {
        let effective = saved.effective(self.narrow.get() || self.mini.get());
        if self.effective_shortcuts.get() == Some(effective) {
            return;
        }
        self.close_connection_popups();
        self.effective_shortcuts.set(Some(effective));
        let widgets: [&gtk::Widget; 3] = [
            self.controller.upcast_ref(),
            self.casting_host.upcast_ref(),
            self.rooms.upcast_ref(),
        ];
        let mut previous_pinned: Option<&gtk::Widget> = None;
        for (index, (widget, pinned)) in widgets.into_iter().zip(effective.pins()).enumerate() {
            let host = if pinned { &self.pinned_targets } else { &self.connect_hosts[index] };
            if widget.parent().as_ref() != Some(host.upcast_ref()) {
                if let Some(parent) = widget.parent().and_downcast::<gtk::Box>() {
                    parent.remove(widget);
                }
                host.append(widget);
            }
            if pinned {
                host.reorder_child_after(widget, previous_pinned);
                previous_pinned = Some(widget);
            }
            self.connect_rows[index].set_visible(!pinned);
        }
        self.pinned_targets.set_visible(previous_pinned.is_some());
        // Integrations remain accessible even when all
        // three remote shortcuts are individually pinned.
        self.connect_menu.set_visible(true);
        self.refresh_connect_indicator();
    }

    /// Don't lose the existing room and casting active-state affordances
    /// when their controls are grouped. The tooltip and accessible label
    /// convey the state as well as the accent.
    fn refresh_connect_indicator(&self) {
        let pins = self.effective_shortcuts.get().unwrap_or_default();
        let casting = self.cast_button().and_then(|button| button.child())
            .is_some_and(|icon| icon.has_css_class("active-output"));
        let active = (!pins.casting && casting)
            || (!pins.rooms && self.rooms.has_css_class("accent"));
        if active { self.connect_menu.add_css_class("accent"); }
        else { self.connect_menu.remove_css_class("accent"); }
        let (private, offline) = self.connect_policy.get();
        let (icon, label) = match (private, offline) {
            (true, true) => ("rufin-airplane-mode-symbolic", localization::tr("Connect — Private and offline")),
            (true, false) => ("rufin-system-lock-screen-symbolic", localization::tr("Connect — Private mode")),
            (false, true) => ("rufin-airplane-mode-symbolic", localization::tr("Connect — Offline")),
            (false, false) => ("rufin-network-hotspot-symbolic",
                localization::tr(if active { "Connect (active session)" } else { "Connect" })),
        };
        if private && offline {
            let overlay = gtk::Overlay::new();
            overlay.set_child(Some(&gtk::Image::from_icon_name(icon)));
            let lock = gtk::Image::from_icon_name("rufin-system-lock-screen-symbolic");
            lock.set_pixel_size(10);
            lock.set_halign(gtk::Align::End);
            lock.set_valign(gtk::Align::End);
            overlay.add_overlay(&lock);
            self.connect_menu.set_child(Some(&overlay));
        } else {
            self.connect_menu.set_icon_name(icon);
        }
        self.connect_menu.set_tooltip_text(Some(&label));
        self.connect_menu.update_property(&[gtk::accessible::Property::Label(&label)]);
    }

    fn bind_connect_integrations(&self, shell: &Rc<Shell>) {
        use localization::tr;
        use std::cell::Cell;
        let refresh_lastfm = |shell: &Shell, row: &adw::ActionRow| {
            let account = shell.products.scrobbling.preferences().lastfm;
            let suspended = shell.settings.persistence.changes().borrow().ui.no_third_parties();
            let (message, class) = if suspended {
                (tr("External activity suspended"), "disabled")
            } else if account.connected && (account.enabled || account.now_playing_enabled) {
                (format!("{} · {}", account.username, tr("Connected")), "connected")
            } else if account.connected {
                (format!("{} · {}", account.username, tr("Connected — activity disabled")), "disabled")
            } else if account.saved {
                (tr("Reconnect"), "needs-attention")
            } else {
                (tr("Not connected"), "disconnected")
            };
            row.set_subtitle(&gtk::glib::markup_escape_text(&message));
            for state in ["connected", "disabled", "needs-attention", "disconnected"] {
                if state == class { row.add_css_class(state); } else { row.remove_css_class(state); }
            }
        };
        self.lastfm_row.add_css_class("freequency-lastfm");
        refresh_lastfm(shell, &self.lastfm_row);
        let owner = shell.products.scrobbling.clone();
        let (weak, row) = (Rc::downgrade(shell), self.lastfm_row.downgrade());
        crate::widgets::settings::follow_while_mapped(
            &self.lastfm_row, move || owner.status_changes(), move |_| {
                if let (Some(shell), Some(row)) = (weak.upgrade(), row.upgrade()) {
                    refresh_lastfm(&shell, &row);
                }
            },
        );
        let (weak, row) = (Rc::downgrade(shell), self.lastfm_row.downgrade());
        shell.settings.refresh_while_mapped(&self.lastfm_row, move |_| {
            if let (Some(shell), Some(row)) = (weak.upgrade(), row.upgrade()) {
                refresh_lastfm(&shell, &row);
            }
        });
        let row = self.discord_row.downgrade();
        shell.settings.refresh_while_mapped(&self.discord_row, move |settings| {
            if let Some(row) = row.upgrade() {
                let presence = &settings.rich_presence;
                row.set_subtitle(&tr(if settings.no_third_parties() {
                    "External activity suspended"
                } else if !presence.enabled {
                    "Presence disabled"
                } else if presence.client_id.is_empty() {
                    "Application ID not configured"
                } else {
                    "Presence enabled (connection not verified)"
                }));
            }
        });

        let (lastfm, lastfm_list) = integration_popup(&self.integration_menus[0]);
        let account = adw::ActionRow::builder().title("Last.fm").build();
        let scrobbling = adw::SwitchRow::builder().title(tr("Scrobbling")).build();
        let now_playing = adw::SwitchRow::builder().title(tr("Now Playing")).build();
        let connect = adw::ActionRow::builder().title(tr("Connect account in Settings")).activatable(true).build();
        let settings_row = adw::ActionRow::builder().title(tr("Settings")).activatable(true).build();
        for widget in [account.upcast_ref::<gtk::Widget>(), scrobbling.upcast_ref(), now_playing.upcast_ref(), connect.upcast_ref(), settings_row.upcast_ref()] {
            lastfm_list.append(widget);
        }
        let updating = Rc::new(Cell::new(false));
        let refresh: Rc<dyn Fn()> = {
            let (weak, scrobbling, now_playing, account, connect) =
                (Rc::downgrade(shell), scrobbling.downgrade(), now_playing.downgrade(), account.downgrade(), connect.downgrade());
            let guard = updating.clone();
            Rc::new(move || {
                let (Some(shell), Some(scrobbling), Some(now_playing), Some(account), Some(connect)) =
                    (weak.upgrade(), scrobbling.upgrade(), now_playing.upgrade(), account.upgrade(), connect.upgrade()) else { return; };
                let state = shell.products.scrobbling.preferences().lastfm;
                guard.set(true);
                scrobbling.set_active(state.enabled);
                now_playing.set_active(state.now_playing_enabled);
                let suspended = shell.settings.persistence.changes().borrow().ui.no_third_parties();
                account.set_subtitle(&tr(if suspended { "External activity suspended" }
                    else if state.connected { "Connected" } else { "Not connected" }));
                connect.set_sensitive(!suspended);
                connect.set_title(&tr(if state.connected { "Reconnect account in Settings" } else { "Connect account in Settings" }));
                guard.set(false);
            })
        };
        for (switch, now) in [(scrobbling, false), (now_playing, true)] {
            let (weak, guard, refresh) = (Rc::downgrade(shell), updating.clone(), refresh.clone());
            switch.connect_active_notify(move |row| {
                if guard.get() { return; }
                let Some(shell) = weak.upgrade() else { return; };
                let mut preferences = shell.products.scrobbling.preferences();
                let field = if now { &mut preferences.lastfm.now_playing_enabled } else { &mut preferences.lastfm.enabled };
                if *field != row.is_active() {
                    *field = row.is_active();
                    if let Err(error) = shell.products.scrobbling.save(preferences) {
                        shell.control_feedback.show_feedback_toast(error.to_string());
                    }
                }
                refresh();
            });
        }
        let owner = shell.products.scrobbling.clone();
        let update = refresh.clone();
        crate::widgets::settings::follow_while_mapped(&lastfm, move || owner.status_changes(), move |_| update());
        shell.settings.refresh_while_mapped(&lastfm, move |_| refresh());
        for row in [connect, settings_row] {
            let (weak, child, main) = (Rc::downgrade(shell), lastfm.downgrade(), self.connect_menu.downgrade());
            row.connect_activated(move |_| {
                if let Some(child) = child.upgrade() { child.popdown(); }
                if let Some(main) = main.upgrade() { main.popdown(); }
                if let Some(shell) = weak.upgrade() {
                    crate::preferences::preferences::present_lastfm_preferences(&shell);
                }
            });
        }

        let (discord, discord_list) = integration_popup(&self.integration_menus[1]);
        let presence = adw::SwitchRow::builder().title(tr("Discord Rich Presence")).build();
        shell.settings.bind_switch(&presence, "Discord presence setting",
            |settings| &mut settings.rich_presence.enabled, |_| {});
        let state = adw::ActionRow::builder().title("Discord").build();
        let row = state.downgrade();
        shell.settings.refresh_while_mapped(&discord, move |settings| {
            if let Some(row) = row.upgrade() {
                row.set_subtitle(&tr(if settings.no_third_parties() { "External activity suspended" }
                    else if !settings.rich_presence.enabled { "Presence disabled" }
                    else if settings.rich_presence.client_id.is_empty() { "Application ID not configured" }
                    else { "Presence enabled (connection not verified)" }));
            }
        });
        discord_list.append(&state);
        discord_list.append(&presence);
        let settings_row = adw::ActionRow::builder().title(tr("Settings")).activatable(true).build();
        discord_list.append(&settings_row);
        let (weak, child, main) = (Rc::downgrade(shell), discord.downgrade(), self.connect_menu.downgrade());
        settings_row.connect_activated(move |_| {
            if let Some(child) = child.upgrade() { child.popdown(); }
            if let Some(main) = main.upgrade() { main.popdown(); }
            if let Some(shell) = weak.upgrade() {
                crate::preferences::preferences::present_discord_preferences(&shell);
            }
        });

        for (row, offline) in [(&self.private_row, false), (&self.offline_row, true)] {
            let guard = Rc::new(Cell::new(false));
            let (shown, updating) = (row.downgrade(), guard.clone());
            shell.settings.refresh_while_mapped(row, move |settings| {
                if let Some(row) = shown.upgrade() {
                    updating.set(true);
                    row.set_active(if offline { settings.application.offline } else { settings.application.private_mode });
                    updating.set(false);
                }
            });
            let weak = Rc::downgrade(shell);
            row.connect_active_notify(move |row| {
                if guard.get() { return; }
                let Some(shell) = weak.upgrade() else { return; };
                let on = row.is_active();
                if offline {
                    if let Err(error) = shell.products.source.set_offline_shown(on) {
                        shell.control_feedback.show_feedback_toast(error.to_string());
                    }
                } else {
                    shell.set_private_mode(on);
                }
                let current = shell.settings.persistence.changes().borrow().ui.application.clone();
                guard.set(true);
                row.set_active(if offline { current.offline } else { current.private_mode });
                guard.set(false);
            });
        }
        let weak = Rc::downgrade(shell);
        shell.settings.refresh_while_mapped(&self.connect_menu, move |settings| {
            if let Some(shell) = weak.upgrade() {
                let topbar = &shell.chrome.topbar;
                let policy = (settings.application.private_mode, settings.application.offline);
                if topbar.connect_policy.replace(policy) != policy { topbar.refresh_connect_indicator(); }
            }
        });
    }

    /// Puts the fullscreen player's own buttons at the start of the header.
    pub fn host_player_buttons(&self, buttons: &gtk::Box) {
        self.player_host.append(buttons);
    }

    /// While the fullscreen player is open the header holds the player's buttons in place of the
    /// library's; `title` names what is playing there when the player shows no cover.
    pub fn apply_player(&self, open: bool, title: bool) {
        if self.player.replace((open, title)) != (open, title) {
            self.sync_mode();
        }
    }

    /// The header shows the library's controls, the fullscreen player's, or the mini player's.
    fn sync_mode(&self) {
        let mini = self.mini.get();
        let (player, title) = self.player.get();
        let library = !player || mini;
        // A button hidden while it was pressed or under the pointer would fade out of that look
        // when shown again: the buttons take their look at once as the header changes.
        if self.back.is_visible() != (library && !mini) {
            crate::player::fullscreen::arrive(&self.header, "settling");
        }
        // The player's buttons take the library's slots; an empty host would shift them.
        self.player_host.set_visible(!library);
        self.back.set_visible(library && !mini);
        self.forward.set_visible(library && !mini);
        self.home.set_visible(library && !mini);
        self.source.set_visible(library);
        self.navigation.set_visible(true); // Connect stays accessible in mini.
        self.actions.set_visible(!mini);
        let title_widget: &gtk::Widget = if mini || (player && title) {
            self.mini_title.upcast_ref()
        } else if player {
            self.no_title.upcast_ref()
        } else {
            self.search_host.upcast_ref()
        };
        if self.header.title_widget().as_ref() != Some(title_widget) {
            if title_widget != self.search_host.upcast_ref::<gtk::Widget>() {
                self.close_search_popup();
            }
            self.header.set_title_widget(Some(title_widget));
        }
    }

    /// Shows the Search everything key in the search field; none hides it.
    pub fn set_search_accelerator(&self, accelerator: &str) {
        self.search_shortcut.set_accelerator(accelerator);
        self.search_shortcut.set_visible(!accelerator.is_empty());
    }

    /// Bind before the slow startup path can map the window; minimize and
    /// close must remain usable even while the library opens.
    #[cfg(target_os = "windows")]
    pub fn bind_window_controls(&self, window: &gtk::ApplicationWindow) {
        let weak = window.downgrade();
        self.minimize_window.connect_clicked(move |_| {
            if let Some(window) = weak.upgrade() { window.minimize(); }
        });
        let weak = window.downgrade();
        self.close_window.connect_clicked(move |_| {
            // Keep the existing close-request / Clean Shutdown owner.
            if let Some(window) = weak.upgrade() { window.close(); }
        });
        let weak = window.downgrade();
        self.fullscreen_toggle.connect_clicked(move |_| {
            let Some(window) = weak.upgrade() else { return };
            if let Some(action) = window.lookup_action("window-primary-mode") {
                action.activate(None);
            } else if window.is_maximized() {
                window.unmaximize();
            } else {
                window.maximize();
            }
        });
        let update = |window: &gtk::ApplicationWindow, button: &gtk::Button| {
            let (icon, action) = if window.is_fullscreen() {
                ("rufin-view-restore-symbolic", localization::msgid("Exit Fullscreen"))
            } else if window.is_maximized() {
                ("window-restore-symbolic", localization::msgid("Restore window"))
            } else {
                ("window-maximize-symbolic", localization::msgid("Maximize window"))
            };
            button.set_icon_name(icon);
            let label = localization::tr(action);
            let hint = localization::tr("Window modes: right click or Shift+F10");
            button.set_tooltip_text(Some(&format!("{label}\n{hint}")));
            button.update_property(&[gtk::accessible::Property::Label(&label), gtk::accessible::Property::Description(&hint)]);
        };
        update(window, &self.fullscreen_toggle);
        // Disable native resize hit targets only while GTK reports fullscreen.
        // Restore the original flag before the deferred fullscreen geometry
        // restoration runs. Normal/maximized window behavior is unchanged.
        let resizable_before_fullscreen = Cell::new(None::<bool>);
        window.connect_notify_local(Some("fullscreened"), move |window, _| {
            if window.is_fullscreen() {
                if resizable_before_fullscreen.get().is_none() {
                    resizable_before_fullscreen.set(Some(window.is_resizable()));
                    window.set_resizable(false);
                }
            } else if let Some(resizable) = resizable_before_fullscreen.take() {
                window.set_resizable(resizable);
            }
        });
        for property in ["fullscreened", "maximized"] {
            let button = self.fullscreen_toggle.downgrade();
            window.connect_notify_local(Some(property), move |window, _| {
                if let Some(button) = button.upgrade() { update(window, &button); }
            });
        }
    }

    #[cfg(target_os = "windows")]
    fn bind_window_context_menu(&self, shell: &Rc<Shell>) {
        use crate::widgets::interactions::{ContextMenuSurface, install_control_context_menu};
        let weak = Rc::downgrade(shell);
        install_control_context_menu(&self.fullscreen_toggle, Rc::new(move |target, _| {
            let Some(shell) = weak.upgrade() else { return };
            let window = &shell.chrome.window;
            use super::window_state::WindowDisplayMode as Mode;
            let current = Mode::current(window.is_fullscreen(), window.is_maximized());
            let menu = ContextMenuSurface::new(target, "window-modes", None);
            for mode in Mode::ALL {
                let label = match mode {
                    Mode::Normal => localization::tr("Normal window"),
                    Mode::Maximized => localization::tr("Maximized window"),
                    Mode::Fullscreen => localization::tr("Fullscreen (borderless)"),
                };
                let id = mode.id();
                let selected = mode == current;
                let window = window.downgrade();
                menu.append_fixed_choice(&label, selected, move || {
                    if let Some(window) = window.upgrade() {
                        if let Some(action) = window.lookup_action("set-window-mode") {
                            action.activate(Some(&id.to_variant()));
                        }
                    }
                });
            }
            menu.popup();
        }));
    }

    pub fn bind(&self, shell: &Rc<Shell>) {
        self.command_center
            .replace(Some(super::command_center::CommandCenter::new(
                shell,
                &self.search_host,
                &self.search_field,
                &self.search_label,
            )));
        super::navigation::install_primary_menu(&self.menu, shell);
        #[cfg(target_os = "windows")]
        self.bind_window_context_menu(shell);
        #[cfg(not(target_os = "windows"))]
        {
            let update_fullscreen = |window: &gtk::ApplicationWindow, button: &gtk::Button| {
                let (icon, text) = if window.is_fullscreen() {
                    ("rufin-view-restore-symbolic", "Exit Fullscreen")
                } else {
                    ("rufin-view-fullscreen-symbolic", "Enter Fullscreen")
                };
                button.set_icon_name(icon);
                crate::widgets::localization::bind_widget_tooltip(button, text);
                crate::widgets::localization::bind_widget_accessible_label(button, text);
            };
            update_fullscreen(&shell.chrome.window, &self.fullscreen_toggle);
            let button = self.fullscreen_toggle.downgrade();
            shell.chrome.window.connect_notify_local(Some("fullscreened"), move |window, _| {
                if let Some(button) = button.upgrade() {
                    update_fullscreen(window, &button);
                }
            });
        }
        crate::preferences::preferences::controller::bind_popover(&shell, &self.controller);
        let offer = crate::preferences::preferences::rooms::bind_popover(shell, &self.rooms);
        self.room_offer.replace(Some(Box::new(offer)));
        // Rows select the same widgets exposed as individually pinned shortcuts.
        // Clicking Connect itself does not open any of the three nested popups.
        let controller = self.controller.downgrade();
        self.connect_rows[0].set_activatable(true);
        self.connect_rows[0].connect_activated(move |_| {
            if let Some(button) = controller.upgrade() { button.popup(); }
        });
        if let Some(button) = self.cast_button() {
            let cast = button.downgrade();
            self.connect_rows[1].set_activatable(true);
            self.connect_rows[1].connect_activated(move |_| {
                if let Some(button) = cast.upgrade() { button.emit_clicked(); }
            });
            if let Some(icon) = button.child() {
                let weak = Rc::downgrade(shell);
                icon.connect_notify_local(Some("css-classes"), move |_, _| {
                    if let Some(shell) = weak.upgrade() { shell.chrome.topbar.refresh_connect_indicator(); }
                });
            }
        }
        let rooms = self.rooms.downgrade();
        self.connect_rows[2].set_activatable(true);
        self.connect_rows[2].connect_activated(move |_| {
            if let Some(button) = rooms.upgrade() { button.popup(); }
        });
        let weak = Rc::downgrade(shell);
        self.rooms.connect_notify_local(Some("css-classes"), move |_, _| {
            if let Some(shell) = weak.upgrade() { shell.chrome.topbar.refresh_connect_indicator(); }
        });
        let shortcuts = shell.settings.current.borrow().layout.connect_shortcuts;
        self.apply_connection_shortcuts(shortcuts);
        self.bind_connect_integrations(shell);

        let weak = Rc::downgrade(shell);
        self.source.set_create_popup_func(move |button| {
            if let Some(shell) = weak.upgrade() {
                let model =
                    crate::preferences::preferences::source::selector::source_submenu(&shell);
                let popover = gtk::PopoverMenu::from_model(Some(&model));
                popover.connect_show(crate::widgets::interactions::align_topbar_popup);
                button.set_popover(Some(&popover));
                crate::widgets::interactions::show_native_menu_icons(&popover);
                crate::widgets::interactions::replace_native_menu_checkmarks(&popover);
            }
        });
    }
}


/// Reuse the native popover and theme of the other connection panels. Nested
/// position is selected by the shared anchor helper and GTK flips at edges.
fn integration_popup(button: &gtk::MenuButton) -> (gtk::Popover, gtk::ListBox) {
    let popover = gtk::Popover::new();
    popover.add_css_class("freequency-connect-child");
    popover.connect_show(crate::widgets::interactions::align_topbar_popup);
    popover.set_autohide(true);
    let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None)
        .css_classes(["boxed-list"]).width_request(238).build();
    popover.set_child(Some(&list));
    button.set_popover(Some(&popover));
    (popover, list)
}
