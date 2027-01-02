use crate::widgets::media_drag::{
    MediaDragPreviewBinding, MediaDragSource, media_drag_content_provider, media_drag_source,
};
use rufin_core::settings::presentation::format_duration_units;
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};

use crate::widgets::cover_controls::cover_play_only_hover_controls;
use crate::widgets::selection::PlayTarget;
use rufin_core::collection_context::CollectionTarget;

use crate::widgets::interactions::{
    CONTEXT_MENU_HOVER_OWNER_CLASS, install_context_menu_openers, replace_native_menu_checkmarks,
    show_native_menu_icons,
};
use adw::prelude::*;
use gtk::{gio, glib};
use rufin_core::artwork::ArtworkBinding;
use rufin_core::playback::QueuePlacement;
use rufin_core::playlists::smart_playlist_display_name;
use rufin_core::route::{CollectionCategory, Route};
use rufin_core::settings::{SidebarPin, SidebarRouteItem};
use rufin_core::source::Pinned;
use tracing::warn;

use super::{Shell, layout::ResolvedLeftSidebarMode, route::RouteStack};
use crate::widgets::controls::install_row_transport_controls;
use crate::widgets::mounted_route::route_current_track;
use localization::{msgid, tr};

const COMPACT_NAV_ICON_SIZE: i32 = 24;
const MOUSE_BACK_BUTTON: u32 = 8;
const MOUSE_FORWARD_BUTTON: u32 = 9;
const COMPACT_RAIL_LABEL_WIDTH: i32 = super::layout::COMPACT_RAIL_WIDTH - 16;
const COMPACT_RAIL_LABEL_WIDTH_CHARS: i32 = 8;
const NAV_SELECTED_CLASS: &str = "selected";
const SIDEBAR_PINS_HEADING_CLASS: &str = "sidebar-pins-heading";
const SIDEBAR_SPACER_CLASS: &str = "sidebar-spacer";
const SIDEBAR_PIN_ROW_CLASS: &str = "sidebar-pin-row";
const SIDEBAR_NEW_PIN_CLASS: &str = "sidebar-new-pin";
const SIDEBAR_PIN_PLAYING_CLASS: &str = "playing";
const SIDEBAR_PIN_COVER_SIZE: i32 = 40;
const COMPACT_SIDEBAR_PIN_COVER_SIZE: i32 = 56;
const PRIMARY_MENU_CLASS: &str = "rufin-primary-menu";
pub(crate) struct NavigationState {
    pub(crate) routes: RefCell<RouteStack>,
    pub(crate) favorite_category: Cell<CollectionCategory>,
    /// The filters a saved pin opens its route with, until the route has opened with them.
    pub(crate) route_filters: RefCell<Option<(Route, rufin_core::filters::ListFilters)>>,
    pin_generation: Cell<u64>,
    pin_identity: RefCell<Option<Vec<SidebarPin>>>,
    pin_items: RefCell<Vec<SidebarPinItem>>,
    /// The committed changes the pins' rows show.
    pin_changes: rufin_core::shown::ShownChanges,
    pub(super) pin_cancellation: RefCell<Option<library::ReadCancellation>>,
    /// The music folder the pins read under way counts in.
    pin_folder: RefCell<Option<library::FolderKey>>,
}

impl NavigationState {
    pub(crate) fn new(initial_route: Route) -> Self {
        Self {
            routes: RefCell::new(RouteStack::new(initial_route)),
            favorite_category: Cell::new(CollectionCategory::Tracks),
            route_filters: RefCell::new(None),
            pin_generation: Cell::new(0),
            pin_identity: RefCell::new(None),
            pin_items: RefCell::new(Vec::new()),
            pin_changes: Default::default(),
            pin_cancellation: RefCell::new(None),
            pin_folder: RefCell::new(None),
        }
    }
}

pub(crate) struct NavigationWidgets {
    pub(super) sidebar_modes: gtk::Overlay,
    pub(super) split_view: adw::OverlaySplitView,
    pub(super) left_resize_handle: gtk::Box,
    pub(super) normal_nav_panel: gtk::Box,
    pub(super) brand_neon: gtk::DrawingArea,
    pub(super) brand_art: gtk::Image,
    pub(super) recognition_brand_button: gtk::Button,
    pub(super) recognition_rail_button: gtk::Button,
    pub(super) recognition_rail_indicator: gtk::Box,
    /// The full sidebar's entries, which keep their width while the sidebar moves.
    pub(super) normal_nav: gtk::Box,
    pub(super) normal_nav_routes: adw::Sidebar,
    pub(super) normal_nav_tail: adw::Sidebar,
    pub(super) normal_nav_tail_divider: gtk::Separator,
    pub(super) playlist_tree: super::playlist_tree::PlaylistTree,
    pub(super) normal_nav_head_len: Cell<usize>,
    pub(super) normal_nav_pins: gtk::Box,
    pub(super) compact_nav_slot: gtk::Box,
    pub(super) compact_nav: gtk::Box,
    /// Whether the sidebar is the rail rather than the full list.
    pub(super) rail_shown: Cell<bool>,
    /// Carries the icons and saved covers between the rail and the full list.
    pub(super) morph: super::sidebar_morph::SidebarMorph,
}

/// The first widget of type `T` in `root`, itself included.
fn first_of<T: IsA<gtk::Widget>>(root: &gtk::Widget) -> Option<T> {
    if let Some(found) = root.downcast_ref::<T>() {
        return Some(found.clone());
    }
    let mut child = root.first_child();
    while let Some(widget) = child {
        if let Some(found) = first_of::<T>(&widget) {
            return Some(found);
        }
        child = widget.next_sibling();
    }
    None
}

/// Every widget in `root` that `keep` takes, in order; what it takes is not looked into.
fn all_of(root: &gtk::Widget, keep: &dyn Fn(&gtk::Widget) -> bool, found: &mut Vec<gtk::Widget>) {
    if keep(root) {
        found.push(root.clone());
        return;
    }
    let mut child = root.first_child();
    while let Some(widget) = child {
        all_of(&widget, keep, found);
        child = widget.next_sibling();
    }
}

/// Whether `widget` is the page its stacks show, up to `root`.
fn shown_in(widget: &gtk::Widget, root: &gtk::Widget) -> bool {
    let mut at = Some(widget.clone());
    while let Some(widget) = at.filter(|widget| widget != root) {
        if !widget.is_child_visible() || !widget.is_visible() {
            return false;
        }
        at = widget.parent();
    }
    true
}

/// What travels when the sidebar moves between the rail and the full list: each entry's icon
/// and each saved cover, as the shape it leaves shows it (`to_list` when that is the rail).
/// None where the two do not hold the same entries.
pub(super) fn sidebar_travellers(
    shell: &Shell,
    to_list: bool,
) -> Vec<super::sidebar_morph::Traveller> {
    use super::sidebar_morph::{Carried, Traveller};
    let view = &shell.navigation_view;
    let mut rail = Vec::new();
    let mut child = view.compact_nav.first_child();
    while let Some(widget) = child {
        child = widget.next_sibling();
        rail.push(widget);
    }
    let mut icons = Vec::new();
    for sidebar in [&view.normal_nav_routes, &view.normal_nav_tail] {
        all_of(sidebar.upcast_ref(), &|widget| {
            widget.is::<gtk::Image>() && !widget
                .ancestor(gtk::Button::static_type())
                .is_some_and(|button| button.has_css_class("freequency-playlist-chevron"))
        }, &mut icons);
    }
    let route_rail = rail.iter().filter(|widget|
        SidebarRouteItem::from_stable_id(widget.widget_name().as_str()).is_some()
    ).collect::<Vec<_>>();
    if icons.len() != route_rail.len() {
        return Vec::new();
    }
    let theme = gtk::IconTheme::for_display(&view.morph.display());
    let mut travellers = icons
        .iter()
        .zip(route_rail.iter().copied())
        .filter_map(|(list, button)| {
            let name = list.downcast_ref::<gtk::Image>()?.icon_name()?;
            let icon = theme.lookup_icon(
                &name,
                &[],
                COMPACT_NAV_ICON_SIZE,
                view.morph.scale_factor(),
                view.morph.direction(),
                gtk::IconLookupFlags::FORCE_SYMBOLIC,
            );
            Some(Traveller {
                carried: Carried::Icon(icon),
                rail: first_of::<gtk::Image>(button)?.upcast(),
                list: list.clone(),
            })
        })
        .collect::<Vec<_>>();
    // A saved cover travels as it is drawn, a mosaic as its four pictures.
    let (rail_root, list_root) = (
        view.compact_nav.clone().upcast::<gtk::Widget>(),
        view.normal_nav_pins.clone().upcast::<gtk::Widget>(),
    );
    let (mut rail_covers, mut list_covers) = (Vec::new(), Vec::new());
    for widget in rail.iter().filter(|widget|
        SidebarRouteItem::from_stable_id(widget.widget_name().as_str()).is_none()
            && !widget.has_css_class("freequency-sidebar-divider")
    ) {
        all_of(
            widget,
            &|widget| widget.has_css_class("cover-tile") && shown_in(widget, &rail_root),
            &mut rail_covers,
        );
    }
    all_of(
        &list_root,
        &|widget| widget.has_css_class("cover-tile") && shown_in(widget, &list_root),
        &mut list_covers,
    );
    if rail_covers.len() == list_covers.len() {
        travellers.extend(
            rail_covers
                .into_iter()
                .zip(list_covers)
                .map(|(rail, list)| {
                    let leaves = if to_list { &rail } else { &list };
                    Traveller {
                        carried: Carried::Picture(
                            gtk::WidgetPaintable::new(Some(leaves)).current_image(),
                        ),
                        rail,
                        list,
                    }
                }),
        );
    }
    travellers
}

pub(super) fn build_normal_navigation(shell: &Rc<Shell>) {
    let view = &shell.navigation_view;
    let mut head_count = 0;
    let mut tail_count = 0;
    let mut after_playlists = false;
    let mut tail_boundary = false;
    {
        let settings = shell.settings.current.borrow();
        let expanded = settings.sidebar.playlist_tree_expanded;
        for group in settings.sidebar.visible_route_groups() {
            let head = adw::SidebarSection::new();
            let tail = adw::SidebarSection::new();
            let mut head_items = 0;
            let mut tail_items = 0;
            for (group_index, entry) in group.into_iter().enumerate() {
                let descriptor = rufin_core::route::sidebar_route_descriptor(entry.item);
                let sidebar_item = adw::SidebarItem::new(&tr(descriptor.title));
                sidebar_item.set_icon_name(Some(descriptor.icon_name));
                if entry.item == SidebarRouteItem::Playlists {
                    let description = if expanded { tr("Collapse playlists") } else { tr("Expand playlists") };
                    let expand = gtk::Button::builder()
                        .icon_name(if expanded { "rufin-pan-down-symbolic" } else { "rufin-go-next-symbolic" })
                        .tooltip_text(&description)
                        .css_classes(["flat", "freequency-playlist-chevron"])
                        .build();
                    expand.update_property(&[gtk::accessible::Property::Label(&description)]);
                    let weak = Rc::downgrade(shell);
                    expand.connect_clicked(move |_| {
                        if let Some(shell) = weak.upgrade() {
                            super::playlist_tree::toggle(&shell);
                        }
                    });
                    sidebar_item.set_suffix(Some(&expand));
                }
                if after_playlists {
                    if tail_count == 0 && tail_items == 0 {
                        tail_boundary = group_index == 0;
                    }
                    tail.append(sidebar_item);
                    tail_items += 1;
                } else {
                    head.append(sidebar_item);
                    head_items += 1;
                }
                if expanded && entry.item == SidebarRouteItem::Playlists {
                    after_playlists = true;
                }
            }
            if head_items > 0 {
                view.normal_nav_routes.append(head);
                head_count += head_items;
            }
            if tail_items > 0 {
                view.normal_nav_tail.append(tail);
                tail_count += tail_items;
            }
        }
    }
    view.normal_nav_head_len.set(head_count);
    view.normal_nav_tail.set_visible(tail_count > 0);
    view.normal_nav_tail_divider.set_visible(tail_count > 0 && tail_boundary);
    super::playlist_tree::PlaylistTree::sync(shell);
    append_sidebar_pins(shell);
}

pub(super) fn build_compact_navigation(shell: &Rc<Shell>) {
    {
        let settings = shell.settings.current.borrow();
        for (index, group) in settings.sidebar.visible_route_groups().into_iter().enumerate() {
            if index > 0 {
                let line = gtk::Separator::new(gtk::Orientation::Horizontal);
                line.add_css_class("freequency-sidebar-divider");
                line.set_can_focus(false);
                shell.navigation_view.compact_nav.append(&line);
            }
            for entry in group {
                shell.navigation_view.compact_nav.append(&rail_button(shell, entry.item));
            }
        }
    }
    append_compact_sidebar_pins(shell);
    shell.navigation_view.compact_nav.append(&sidebar_spacer());
}

pub(super) fn rebuild_navigation(shell: &Rc<Shell>) {
    request_sidebar_pins(shell);
    shell.navigation_view.normal_nav_routes.remove_all();
    shell.navigation_view.normal_nav_tail.remove_all();
    clear_box(&shell.navigation_view.normal_nav_pins);
    clear_box(&shell.navigation_view.compact_nav);
    build_normal_navigation(shell);
    build_compact_navigation(shell);
    update_navigation_selection(shell.as_ref());
    update_sidebar_pin_playback(shell.as_ref());
}

impl Shell {
    /// The two scorpion buttons are projections of a single recognition anchor.
    /// During a sidebar transition choose the targetable projection, not an
    /// invisible but still allocated widget.
    #[cfg(target_os = "windows")]
    pub(crate) fn recognition_anchor_bounds(&self) -> Option<(i32, i32, i32, i32)> {
        let view = &self.navigation_view;
        if self.fullscreen_player_visible() || !view.split_view.shows_sidebar() { return None; }
        let (button, sidebar) = if view.compact_nav_slot.can_target() {
            (&view.recognition_rail_button, &view.compact_nav_slot)
        } else {
            (&view.recognition_brand_button, &view.normal_nav_panel)
        };
        if !button.is_mapped() { return None; }
        let bounds = button.compute_bounds(&self.chrome.topbar.window_content)?;
        // Point at the active sidebar's right edge, with the scorpion's
        // vertical center. Recompute with the existing allocation pass.
        let right = sidebar.compute_bounds(&self.chrome.topbar.window_content)
            .map_or(bounds.x() + bounds.width(), |panel| panel.x() + panel.width());
        Some(((right.round() as i32 - 1).max(0), bounds.y().round() as i32,
            1, (bounds.height().round() as i32).max(1)))
    }

    pub(crate) fn refresh_brand_glow(&self) {
        self.navigation_view.brand_neon.queue_draw();
    }

    /// Reflect the real metadata lookup, not the lifetime of its dialog.
    #[cfg(target_os = "windows")]
    pub(crate) fn set_recognition_indicator(&self, active: bool) {
        let button = &self.navigation_view.recognition_rail_button;
        self.navigation_view.recognition_rail_indicator.set_visible(active);
        if active {
            button.add_css_class("recognition-active");
        } else {
            button.remove_css_class("recognition-active");
        }
        let label = if active {
            tr("Identifying music...")
        } else {
            tr("Identify music")
        };
        button.set_tooltip_text(Some(&label));
        button.update_property(&[gtk::accessible::Property::Label(&label)]);
    }

    pub(crate) fn follow_settings(self: &Rc<Self>) {
        request_sidebar_pins(self);
        let weak = Rc::downgrade(self);
        #[cfg(target_os = "windows")]
        let tray_policy = std::cell::Cell::new({
            let settings = self.settings.current.borrow();
            (settings.tray_enabled, settings.window_behavior())
        });
        self.settings.follow(move |previous| {
            let Some(shell) = weak.upgrade() else { return };
            #[cfg(target_os = "windows")]
            {
                let policy = {
                    let settings = shell.settings.current.borrow();
                    (settings.tray_enabled, settings.window_behavior())
                };
                let old = tray_policy.replace(policy);
                if old.0 != policy.0 {
                    shell.reconcile_tray_enabled(policy.0);
                } else if old.1 != policy.1 {
                    shell.refresh_tray_window_policy();
                }
            }
            if let Some(previous) = previous {
                shell.follow_remote_settings(previous);
            }
        });
    }

    /// What this window shows of preferences another writer changed, as its own controls do
    /// when they change them.
    fn follow_remote_settings(self: &Rc<Self>, previous: &rufin_core::settings::app::Settings) {
        let current = self.settings.current.borrow().clone();
        if previous.input != current.input {
            super::shortcuts::apply(self);
        }
        if previous.sidebar != current.sidebar {
            let mut prior_sidebar = previous.sidebar.clone();
            prior_sidebar.expanded_playlist_folders = current.sidebar.expanded_playlist_folders.clone();
            prior_sidebar.playlist_tree_orders = current.sidebar.playlist_tree_orders.clone();
            if prior_sidebar == current.sidebar {
                super::playlist_tree::PlaylistTree::sync(self);
            } else {
                self.rebuild_sidebar_navigation();
                self.refresh_mounted_radio();
            }
        }
        let lyrics_shown = previous.lyrics.preferences != current.lyrics.preferences;
        if previous.appearance != current.appearance
            || lyrics_shown
            || previous.application.decorative_motion_reduced() != current.application.decorative_motion_reduced()
            || previous.application.grid_favorite_badges != current.application.grid_favorite_badges
            || previous.application.grid_star_ratings != current.application.grid_star_ratings
            || previous.application.fit_covers != current.application.fit_covers
        {
            self.appearance.apply(&current);
            self.player_ui.refresh_fullscreen_background();
            self.player_ui.refresh_freequency_artist_photo();
            self.publish_controller_appearance();
        }
        if previous.appearance.freequency_artist_lyrics_context != current.appearance.freequency_artist_lyrics_context
            || previous.appearance.freequency_artist_gallery_cycle != current.appearance.freequency_artist_gallery_cycle
        {
            self.player_ui.reload_freequency_artist();
        }
        if previous.appearance.freequency_artist_framing != current.appearance.freequency_artist_framing {
            self.refresh_mounted_catalog();
        }
        if previous.application.decorative_motion_reduced() != current.application.decorative_motion_reduced()
            || previous.appearance.freequency_artist_motion != current.appearance.freequency_artist_motion
            || previous.appearance.freequency_artist_motion_images != current.appearance.freequency_artist_motion_images
            || previous.appearance.freequency_artist_media_areas != current.appearance.freequency_artist_media_areas
        {
            self.artwork.refresh_animation_policy();
            self.player_ui.sync_visualizer_state();
            self.player_ui.reload_freequency_artist();
            self.refresh_mounted_catalog();
        }
        if previous.application.freequency_performance_profile != current.application.freequency_performance_profile {
            self.artwork.refresh_animation_policy();
        }
        if previous.layout != current.layout {
            self.update_layout();
        }
        if previous.layout.dock_instruments != current.layout.dock_instruments
            || previous.layout.dock_eq_shortcuts != current.layout.dock_eq_shortcuts
        {
            self.player_ui.apply_bottom_player_layout();
        }
        if previous.volume_step != current.volume_step {
            self.player_ui.sync_volume_step();
        }
        if previous.library_lists != current.library_lists {
            self.refresh_page_displays();
        }
        if previous.application.home_blocks != current.application.home_blocks
            || previous.application.home != current.application.home
            || previous.application.quick_mix != current.application.quick_mix
        {
            self.refresh_mounted_home();
        }
        if previous.application.search_scope != current.application.search_scope
            || previous.application.search_sections != current.application.search_sections
        {
            self.search_session.follow_settings();
        }
        if lyrics_shown {
            self.player_ui.render_lyrics_presentation();
        }
        // Whether videos play, where their picture does, and what rows mark.
        let video = |settings: &rufin_core::settings::app::Settings| {
            let playback = &settings.playback;
            (
                playback.show_video,
                playback.video_mode,
                playback.video_in_sidebar,
                playback.lyrics_on_video,
            )
        };
        if video(previous) != video(&current) {
            self.player_ui.sync_picture();
            if previous.playback.show_video != current.playback.show_video {
                self.refresh_page_displays();
            }
        }
        #[cfg(target_os = "windows")]
        if previous.playback.audio_output != current.playback.audio_output {
            self.refresh_tray_audio_outputs();
        }
        // Private mode, offline, or the first run's setup ending.
        if previous.private() != current.private()
            || previous.no_third_parties() != current.no_third_parties()
        {
            self.refresh_tray();
            self.reconcile_mounted_route();
            self.update_media_controls();
            self.player_ui.render_lyrics_panel();
        }
    }

    pub(crate) fn rebuild_sidebar_navigation(self: &Rc<Self>) {
        rebuild_navigation(self);
        self.update_layout();
    }

    /// Keeps a saved filter among the pins and shows it: its picture may be all that changed.
    pub(crate) fn save_sidebar_view(self: &Rc<Self>, saved: SidebarPin) {
        self.settings
            .update_app_settings("Saved filter", |settings| settings.sidebar.save_view(saved));
        self.navigation.pin_identity.replace(None);
        request_sidebar_pins(self);
    }

    /// Opens a saved filter's list with its filters on, in the library it was saved in.
    pub(crate) fn open_saved(self: &Rc<Self>, list: &rufin_core::saved::SavedList) {
        if list.is_physical_folder() {
            if list.folder_scope_matches(self.products.source.selected_library().as_ref())
                && list.folder_scope_matches(self.selected_library().as_deref()) {
                self.open_list(list);
            } else {
                self.control_feedback.show_feedback_toast(tr(msgid("Select the original source and music folder")));
            }
            return;
        }
        let shell = Rc::clone(self);
        let list = list.clone();
        glib::spawn_future_local(async move {
            if shell
                .products
                .source
                .select_saved(list.clone())
                .await
                .is_ok()
            {
                shell.open_list(&list);
            }
        });
    }

    /// Opens a list of the selected library with its filters on.
    pub(crate) fn open_list(self: &Rc<Self>, list: &rufin_core::saved::SavedList) {
        if list.route == Route::Favorites {
            self.navigation.favorite_category.set(list.category);
        }
        self.navigation
            .route_filters
            .replace(Some((list.route.clone(), list.filters.clone())));
        if self.navigation.routes.borrow().current() == &list.route {
            self.replace_current_route_when_ready();
        } else {
            self.navigate(list.route.clone());
        }
    }

    pub(crate) fn set_sidebar_pin(self: &Rc<Self>, pin: SidebarPin, pinned: bool) {
        let station = matches!(pin, SidebarPin::Station { .. });
        if !pinned {
            self.products.source.forget_saved(&pin);
        }
        if self
            .settings
            .update_app_settings("Pins setting", |settings| {
                settings.sidebar.set_pinned(pin, pinned)
            })
            .is_some()
        {
            request_sidebar_pins(self);
            // The Radio page's cards show whether their stations are pinned.
            if station {
                self.refresh_mounted_radio();
            }
        }
    }

    fn pin_sidebar_first(self: &Rc<Self>, pin: SidebarPin) {
        if self
            .settings
            .update_app_settings("Pins setting", |settings| settings.sidebar.pin_first(pin))
            .is_some()
        {
            request_sidebar_pins(self);
        }
    }

    fn reorder_sidebar_pin(
        self: &Rc<Self>,
        moved: &SidebarPin,
        target: &SidebarPin,
        after: bool,
    ) -> bool {
        let changed = self
            .settings
            .update_app_settings("Pins order", |settings| {
                settings.sidebar.reorder_pin(moved, target, after)
            })
            .is_some();
        if changed {
            reorder_current_sidebar_pin_projection(self, moved, target, after);
        }
        changed
    }
}

pub(super) fn update_navigation_selection(shell: &Shell) {
    let active_route = shell.navigation.routes.borrow().current().clone();
    let pin_is_selected =
        update_pin_selection(&shell.navigation_view.normal_nav_pins, &active_route);
    update_native_route_selection(shell, &active_route, pin_is_selected);
    update_button_navigation_selection(&shell.navigation_view.compact_nav, &active_route);
    shell.navigation_view.playlist_tree.select_route(&active_route);
}

pub(crate) fn update_sidebar_pin_playback(shell: &Shell) {
    let current = route_current_track(shell.player_ui.selected_playback().as_deref());
    let playback_context_id = current
        .as_ref()
        .and_then(|current| current.context.as_ref())
        .map(|context| context.context_id.as_ref());

    let mut pin_rows = sidebar_pin_widgets(&shell.navigation_view.normal_nav_pins);
    pin_rows.extend(sidebar_pin_widgets(&shell.navigation_view.compact_nav));
    let playing_context_id = playback_context_id.and_then(|playback_context_id| {
        pin_rows
            .iter()
            .filter(|(_, pin_context_id)| {
                rufin_core::collection_context::plays_context(pin_context_id, playback_context_id)
            })
            .max_by_key(|(_, pin_context_id)| {
                (
                    pin_context_id.as_str() == playback_context_id,
                    pin_context_id.len(),
                )
            })
            .map(|(_, pin_context_id)| pin_context_id.clone())
    });
    for (widget, pin_context_id) in pin_rows {
        if playing_context_id.as_ref() == Some(&pin_context_id) {
            widget.add_css_class(SIDEBAR_PIN_PLAYING_CLASS);
        } else {
            widget.remove_css_class(SIDEBAR_PIN_PLAYING_CLASS);
        }
    }
}

fn sidebar_pin_widgets(container: &gtk::Box) -> Vec<(gtk::Widget, String)> {
    let mut pin_rows = Vec::new();
    let mut child = container.first_child();
    while let Some(widget) = child {
        child = widget.next_sibling();
        if let Some(pin_context_id) = widget
            .has_css_class(SIDEBAR_PIN_ROW_CLASS)
            .then(|| widget.widget_name())
            .and_then(|name| name.strip_prefix("sidebar-pin-").map(str::to_string))
        {
            pin_rows.push((widget, pin_context_id));
        }
    }
    pin_rows
}

fn clear_box(container: &gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

fn sidebar_spacer() -> gtk::Box {
    let spacer = gtk::Box::new(gtk::Orientation::Vertical, 0);
    spacer.add_css_class(SIDEBAR_SPACER_CLASS);
    spacer.set_vexpand(true);
    spacer
}

fn update_pin_selection(container: &gtk::Box, active_route: &Route) -> bool {
    let active_pin_key = sidebar_pin_route_key(active_route);
    let mut selected = false;
    let mut child = container.first_child();
    while let Some(widget) = child {
        child = widget.next_sibling();
        if !widget.has_css_class(SIDEBAR_PIN_ROW_CLASS) {
            continue;
        }
        let row_selected = active_pin_key
            .as_ref()
            .is_some_and(|key| widget.widget_name().as_str() == key);
        if row_selected {
            widget.add_css_class(NAV_SELECTED_CLASS);
            selected = true;
        } else {
            widget.remove_css_class(NAV_SELECTED_CLASS);
        }
    }
    selected
}

fn update_native_route_selection(shell: &Shell, active_route: &Route, pin_is_selected: bool) {
    let settings = shell.settings.current.borrow();
    let items = settings
        .sidebar
        .route_items
        .iter()
        .filter(|entry| entry.visible);
    let selected_index = if pin_is_selected {
        None
    } else {
        items
            .clone()
            .position(|entry| {
                rufin_core::route::sidebar_route_descriptor(entry.item)
                    .root_route
                    .as_ref() == Some(active_route)
            })
            .map(|index| index as u32)
    };
    let view = &shell.navigation_view;
    let head_len = view.normal_nav_head_len.get();
    for (index, entry) in items.enumerate() {
        let (sidebar, local_index) = if index < head_len {
            (&view.normal_nav_routes, index)
        } else {
            (&view.normal_nav_tail, index - head_len)
        };
        if let Some(item) = sidebar.item(local_index as u32) {
            let descriptor = rufin_core::route::sidebar_route_descriptor(entry.item);
            let icon_name = if selected_index == Some(index as u32) {
                descriptor.selected_icon_name()
            } else {
                descriptor.icon_name
            };
            item.set_icon_name(Some(icon_name));
        }
    }
    let head = selected_index.filter(|index| (*index as usize) < head_len);
    let tail = selected_index.and_then(|index| (index as usize).checked_sub(head_len));
    view.normal_nav_routes.set_selected(head.unwrap_or(gtk::INVALID_LIST_POSITION));
    view.normal_nav_tail.set_selected(tail.map_or(gtk::INVALID_LIST_POSITION, |index| index as u32));
}

pub(super) fn install_normal_navigation_activation(shell: &Rc<Shell>) {
    super::brand_glow::install(shell, &shell.navigation_view.brand_neon);
    // The wide button overlays the art rather than owning it. Relay only
    // changes of pointer-hover state to the image and existing glow surface.
    let brand_art = shell.navigation_view.brand_art.downgrade();
    let brand_neon = shell.navigation_view.brand_neon.downgrade();
    shell.navigation_view.recognition_brand_button.connect_state_flags_changed(
        move |button, previous| {
            let hover = gtk::StateFlags::PRELIGHT;
            if !(previous ^ button.state_flags()).intersects(hover) {
                return;
            }
            if let Some(art) = brand_art.upgrade() {
                if button.state_flags().contains(hover) {
                    art.add_css_class("recognition-hover");
                } else {
                    art.remove_css_class("recognition-hover");
                }
            }
            if let Some(area) = brand_neon.upgrade() {
                area.queue_draw();
            }
        },
    );
    shell.navigation_view.recognition_rail_indicator.set_visible(false);
    #[cfg(target_os = "windows")]
    {
        let rail = &shell.navigation_view.recognition_rail_button;
        let weak_rail = rail.downgrade();
        shell.settings.refresh_while_mapped(rail, move |settings| {
            if let Some(rail) = weak_rail.upgrade() {
                if settings.appearance.freequency_neon {
                    rail.add_css_class("scorpion-neon");
                } else {
                    rail.remove_css_class("scorpion-neon");
                }
            }
        });
    }
    for button in [
        &shell.navigation_view.recognition_brand_button,
        &shell.navigation_view.recognition_rail_button,
    ] {
        button.set_visible(cfg!(target_os = "windows"));
        #[cfg(target_os = "windows")]
        {
            let label = tr("Identify music");
            button.set_tooltip_text(Some(&tr("Identify music — right click for discovery history")));
            button.update_property(&[gtk::accessible::Property::Label(&label)]);
            let weak = Rc::downgrade(shell);
            button.connect_clicked(move |_| {
                if let Some(shell) = weak.upgrade() {
                    shell.identify_music();
                }
            });
            // Reuse the shared secondary/long-press entry point; the history
            // is a view of the recognition dock, not another popup.
            let weak = Rc::downgrade(shell);
            install_context_menu_openers(button, Rc::new(move |_, _| {
                if let Some(shell) = weak.upgrade() {
                    shell.recognition_history();
                }
            }));
        }
    }
    for (sidebar, tail) in [
        (&shell.navigation_view.normal_nav_routes, false),
        (&shell.navigation_view.normal_nav_tail, true),
    ] {
        let weak_shell = Rc::downgrade(shell);
        sidebar.connect_activated(move |_, index| {
            let Some(shell) = weak_shell.upgrade() else { return };
            let offset = if tail { shell.navigation_view.normal_nav_head_len.get() } else { 0 };
            if let Some(item) = sidebar_item_at_position(&shell, offset + index as usize + 1) {
                activate_sidebar_item(&shell, item);
            }
        });
    }
}

fn update_button_navigation_selection(container: &gtk::Box, active_route: &Route) {
    let mut child = container.first_child();
    while let Some(widget) = child {
        child = widget.next_sibling();
        let Some(item) = SidebarRouteItem::from_stable_id(widget.widget_name().as_str()) else {
            continue;
        };
        let descriptor = rufin_core::route::sidebar_route_descriptor(item);
        let selected = descriptor.root_route.as_ref() == Some(active_route);
        if selected {
            widget.add_css_class(NAV_SELECTED_CLASS);
        } else {
            widget.remove_css_class(NAV_SELECTED_CLASS);
        }
        if let Some(icon) = nav_button_icon(&widget) {
            icon.set_icon_name(Some(if selected {
                descriptor.selected_icon_name()
            } else {
                descriptor.icon_name
            }));
        }
    }
}

fn nav_button_icon(widget: &gtk::Widget) -> Option<gtk::Image> {
    widget
        .first_child()
        .and_then(|child| child.downcast::<gtk::Box>().ok())
        .and_then(|content| content.first_child())
        .and_then(|child| child.downcast::<gtk::Image>().ok())
}

pub(super) fn install_primary_menu(button: &gtk::MenuButton, shell: &Rc<Shell>) {
    let popover = primary_menu_popover(shell);
    let weak = Rc::downgrade(shell);
    popover.connect_map(move |popover| {
        if let Some(shell) = weak.upgrade() {
            refresh_primary_menu(popover, &shell);
        }
    });
    button.set_popover(Some(&popover));
}

pub(super) fn popup_primary_menu(shell: &Rc<Shell>) {
    shell.chrome.topbar.menu.popup();
}
pub(crate) fn popdown_primary_menu(shell: &Shell) {
    shell.chrome.topbar.menu.popdown();
}

fn refresh_primary_menu(popover: &gtk::PopoverMenu, shell: &Rc<Shell>) {
    let menu = popover
        .menu_model()
        .and_then(|model| model.downcast::<gio::Menu>().ok())
        .expect("a primary menu popover keeps its mutable menu model");
    replace_primary_menu_model(&menu, shell);
    style_primary_menu(popover);
}

fn primary_menu_popover(shell: &Rc<Shell>) -> gtk::PopoverMenu {
    let menu = gio::Menu::new();
    replace_primary_menu_model(&menu, shell);
    let popover = gtk::PopoverMenu::from_model_full(&menu, gtk::PopoverMenuFlags::empty());
    popover.set_autohide(true);
    popover.set_position(gtk::PositionType::Bottom);
    popover.set_halign(gtk::Align::Start);
    popover.connect_show(crate::widgets::interactions::align_topbar_popup);
    style_primary_menu(&popover);
    popover
}

fn style_primary_menu(popover: &gtk::PopoverMenu) {
    popover.add_css_class(PRIMARY_MENU_CLASS);
    show_native_menu_icons(popover);
    replace_native_menu_checkmarks(popover);
}

pub(super) fn replace_primary_menu_model(menu: &gio::Menu, shell: &Rc<Shell>) {
    menu.remove_all();

    let preferences = gio::Menu::new();
    append_menu_action(
        &preferences,
        &tr("Preferences"),
        "app.preferences",
        "rufin-preferences-system-symbolic",
    );
    append_menu_action(
        &preferences,
        &tr("Keyboard Shortcuts"),
        "app.show-shortcuts",
        "rufin-preferences-desktop-keyboard-shortcuts-symbolic",
    );
    // F5; the menu shows the accelerator the action carries.
    append_menu_action(
        &preferences,
        &tr("Resync Library"),
        "win.refresh-library",
        "rufin-view-refresh-symbolic",
    );
    append_menu_action(
        &preferences,
        &primary_menu_private_mode_label(shell.as_ref()),
        "win.toggle-private-mode",
        "rufin-system-lock-screen-symbolic",
    );
    menu.append_section(None, &preferences);

    let window = gio::Menu::new();
    append_menu_action(
        &window,
        &tr("Listening overview"),
        "win.listening-overview",
        "rufin-activity-overview-symbolic",
    );
    append_menu_action(
        &window,
        &tr("Toggle Fullscreen"),
        "win.toggle-fullscreen",
        if shell.chrome.window.is_fullscreen() {
            "rufin-view-restore-symbolic"
        } else {
            "rufin-view-fullscreen-symbolic"
        },
    );
    append_menu_action(
        &window,
        &primary_menu_sidebar_toggle_label(shell.as_ref()),
        "win.toggle-left-sidebar",
        "rufin-sidebar-show-symbolic",
    );
    menu.append_section(None, &window);

    let information = gio::Menu::new();
    append_menu_action(
        &information,
        &tr("Version History"),
        "win.show-release-notes",
        "rufin-appointment-new-symbolic",
    );
    append_menu_action(
        &information,
        &tr("Logs"),
        "win.troubleshooting",
        "rufin-rich-text-symbolic",
    );
    append_menu_action(
        &information,
        &tr("About Rufin"),
        "app.about",
        "rufin-help-about-symbolic",
    );
    menu.append_section(None, &information);
}

fn append_menu_action(menu: &gio::Menu, label: &str, action: &str, icon_name: &str) {
    let item = gio::MenuItem::new(Some(label), Some(action));
    item.set_icon(&gio::ThemedIcon::new(icon_name));
    menu.append_item(&item);
}

fn primary_menu_sidebar_toggle_label(shell: &Shell) -> String {
    if shell.left_sidebar_mode() == ResolvedLeftSidebarMode::Full {
        tr("Collapse sidebar")
    } else {
        tr("Expand sidebar")
    }
}

fn primary_menu_private_mode_label(shell: &Shell) -> String {
    if shell.settings.current.borrow().application.private_mode {
        tr("Turn off private mode")
    } else {
        tr("Turn on private mode")
    }
}

#[derive(Clone, PartialEq)]
struct SidebarPinItem {
    pin: SidebarPin,
    shown: Pinned,
}

/// What a pinned collection's row shows.
fn pinned_collection(row: &library::Row) -> library::CollectionShown<'_> {
    row.collection()
        .expect("pin_rows returns pinned collections only")
}

impl SidebarPinItem {
    fn stored_pin(&self) -> SidebarPin {
        self.pin.clone()
    }
    /// The pinned collection's row; a station has none.
    fn row(&self) -> Option<&library::Row> {
        match &self.shown {
            Pinned::Row(row) => Some(row),
            Pinned::Station(_) | Pinned::View(_) => None,
        }
    }
    fn name(&self) -> &str {
        match &self.shown {
            Pinned::Row(row) => pinned_collection(row).name,
            Pinned::Station(station) => &station.name,
            Pinned::View(view) => &view.name,
        }
    }
    fn title(&self) -> String {
        let name = self.name();
        if let SidebarPin::SmartPlaylist { playlist_id } = &self.pin {
            smart_playlist_display_name(playlist_id, name)
        } else {
            name.to_owned()
        }
    }
    /// A collection's tracks and its length in seconds.
    fn totals(&self) -> Option<(u32, u32)> {
        let shown = pinned_collection(self.row()?);
        Some((
            shown.track_count.clamp(0, u32::MAX as i64) as u32,
            (shown.duration_millis.max(0) / 1000).min(u32::MAX as i64) as u32,
        ))
    }
    /// A station's genres on one line, or the list and filters of a saved filter.
    fn genres(&self) -> String {
        match &self.shown {
            Pinned::Row(_) => String::new(),
            Pinned::Station(station) => station.genres.join(", "),
            Pinned::View(view) => view.summary.clone(),
        }
    }
    /// The page a collection opens; a station has none.
    fn route(&self) -> Option<Route> {
        Some(Route::of_row(self.row()?).expect("pin_rows returns pinned collections only"))
    }
    /// The row's widget name. A collection's ends in its context id, which plays match.
    fn widget_name(&self) -> String {
        match &self.shown {
            Pinned::Row(_) => self
                .route()
                .as_ref()
                .and_then(sidebar_pin_route_key)
                .expect("a sidebar pin always has a detail route"),
            Pinned::Station(station) => {
                format!(
                    "sidebar-pin-station-key:{}:{}",
                    station.key.unwrap_or_default(),
                    station.channel.as_deref().unwrap_or_default()
                )
            }
            Pinned::View(view) => format!("sidebar-pin-view:{}", view.id),
        }
    }
    /// Opens a collection's page; a station has none, so it plays.
    fn activate(&self, shell: &Rc<Shell>) {
        match &self.shown {
            Pinned::Row(_) => {
                if let Some(route) = self.route() {
                    shell.navigate(route);
                }
            }
            Pinned::Station(station) => {
                crate::library::play_station(shell, station.key, None, station.channel.clone());
            }
            Pinned::View(view) => shell.open_saved(&view.list),
        }
    }
    /// What the pin plays, as core decides for its row.
    fn playback_target(&self) -> Option<PlayTarget> {
        PlayTarget::of_row(self.row()?)
    }
    fn artwork(&self) -> Vec<ArtworkBinding> {
        match &self.shown {
            Pinned::Row(row) => pinned_collection(row)
                .artwork
                .into_iter()
                .map(ArtworkBinding::opaque)
                .collect(),
            Pinned::Station(station) => station
                .artwork_binding
                .as_deref()
                .map(ArtworkBinding::opaque)
                .into_iter()
                .collect(),
            Pinned::View(_) => Vec::new(),
        }
    }
    /// The pin's picture: a collection's cover or mosaic, a station's logo.
    fn cover(&self, shell: &Rc<Shell>, size: i32) -> gtk::Widget {
        match &self.shown {
            Pinned::Row(_) => {
                let cover = shell.artwork.cover_group_projection_for_artwork(
                    &self.artwork(),
                    size,
                    size,
                    matches!(&self.pin, SidebarPin::Genre { .. }),
                );
                cover.set_animated(true);
                cover.widget()
            }
            Pinned::Station(station) => {
                let tile =
                    crate::library::station_cover(shell, station.artwork_binding.as_deref(), size);
                tile.set_animated(true);
                let cover = tile.widget();
                cover.set_valign(gtk::Align::Center);
                cover
            }
            // The picture saved with it, which is a file of Rufin's and no artwork of the
            // library's; without one, the filter's icon.
            Pinned::View(view) => {
                let picture = view
                    .picture
                    .and_then(|_| shell.products.source.saved_picture(&view.id))
                    .and_then(|bytes| {
                        gtk::gdk::Texture::from_bytes(&glib::Bytes::from_owned(bytes)).ok()
                    });
                let cover: gtk::Widget = match picture {
                    Some(texture) => {
                        let picture = gtk::Image::from_paintable(Some(&texture));
                        picture.set_pixel_size(size);
                        picture.set_overflow(gtk::Overflow::Hidden);
                        picture.upcast()
                    }
                    None => {
                        let icon = gtk::Image::from_icon_name(if view.list.is_physical_folder() {
                            "rufin-folders-symbolic"
                        } else {
                            "rufin-filter-symbolic"
                        });
                        icon.set_pixel_size(size / 2);
                        icon.upcast()
                    }
                };
                cover.add_css_class("sidebar-pin-view-cover");
                cover.set_size_request(size, size);
                cover.set_valign(gtk::Align::Center);
                cover
            }
        }
    }
    fn present_context_menu(
        &self,
        target: &gtk::Widget,
        shell: &Rc<Shell>,
        position: Option<(f64, f64)>,
    ) {
        if let Pinned::Station(_) = &self.shown {
            crate::menus::media_menus::present_station_pin_menu(
                target,
                shell,
                self.pin.clone(),
                position,
            );
            return;
        }
        if let Pinned::View(view) = &self.shown {
            crate::menus::media_menus::present_saved_pin_menu(
                target,
                shell,
                self.pin.clone(),
                view,
                position,
            );
            return;
        }
        // The pin's row as committed changes keep it, not as the widget was built with.
        let row = shell
            .navigation
            .pin_items
            .borrow()
            .iter()
            .find(|item| item.pin == self.pin)
            .and_then(|item| item.row().cloned());
        if let Some(row) = row {
            crate::menus::media_menus::present_row_menu(target, shell, row, None, position);
        }
    }
}

fn append_sidebar_pins(shell: &Rc<Shell>) {
    if !shell.settings.current.borrow().sidebar.pins_visible {
        return;
    }
    let pins = sidebar_pin_items(shell);
    if pins.is_empty() {
        return;
    }

    let heading = gtk::Label::new(Some(&tr("Saved")));
    heading.add_css_class(SIDEBAR_PINS_HEADING_CLASS);
    heading.set_xalign(0.0);
    shell.navigation_view.normal_nav_pins.append(&heading);

    for pin in pins {
        shell
            .navigation_view
            .normal_nav_pins
            .append(&sidebar_pin_row(shell, pin));
    }
}

fn append_compact_sidebar_pins(shell: &Rc<Shell>) {
    for pin in sidebar_pin_items(shell) {
        shell
            .navigation_view
            .compact_nav
            .append(&compact_sidebar_pin(shell, pin));
    }
}

pub(crate) fn request_sidebar_pins(shell: &Rc<Shell>) {
    let pins = {
        let settings = shell.settings.current.borrow();
        if !settings.sidebar.pins_visible {
            Vec::new()
        } else {
            settings.sidebar.pins.clone()
        }
    };
    if shell.navigation.pin_identity.borrow().as_ref() == Some(&pins) {
        return;
    }
    if let Some(cancellation) = shell.navigation.pin_cancellation.borrow_mut().take() {
        cancellation.cancel();
    }
    let generation = shell.navigation.pin_generation.get().wrapping_add(1);
    shell.navigation.pin_generation.set(generation);
    shell.navigation.pin_identity.replace(Some(pins.clone()));
    {
        let retained = {
            let mut items = shell.navigation.pin_items.borrow_mut();
            let previous_len = items.len();
            items.retain(|item| pins.contains(&item.stored_pin()));
            (items.len() != previous_len).then(|| items.clone())
        };
        if let Some(retained) = retained {
            reconcile_sidebar_pin_widgets(shell, &retained);
        }
    }
    if pins.is_empty() {
        shell.navigation.pin_items.borrow_mut().clear();
        reconcile_sidebar_pin_widgets(shell, &[]);
        shell.launch_restored(Some(super::startup::Restored::Pins));
        return;
    }

    let cancellation = library::ReadCancellation::new();
    shell
        .navigation
        .pin_cancellation
        .replace(Some(cancellation.clone()));
    shell.navigation.pin_folder.replace(pin_folder(shell));
    let source = shell.products.source.clone();
    let task = shell
        .products
        .runtime
        .spawn(async move { source.pin_rows(&pins, &cancellation).await });
    let shell = Rc::downgrade(shell);
    glib::spawn_future_local(async move {
        let result = task.await.ok().and_then(Result::ok);
        let Some(current) = shell.upgrade() else {
            return;
        };
        if !sidebar_pin_publication_is_current(generation, current.navigation.pin_generation.get())
        {
            return;
        }
        current.navigation.pin_cancellation.borrow_mut().take();
        let Some(rows) = result else {
            current.navigation.pin_identity.borrow_mut().take();
            warn!("failed to load sidebar Pins");
            current.launch_restored(Some(super::startup::Restored::Pins));
            return;
        };
        let mut indexed = rows
            .into_iter()
            .map(|(pin, shown)| (pin.clone(), SidebarPinItem { pin, shown }))
            .collect::<HashMap<_, _>>();
        let items = current
            .settings
            .current
            .borrow()
            .sidebar
            .pins
            .iter()
            .filter_map(|pin| indexed.remove(pin))
            .collect::<Vec<_>>();
        if *current.navigation.pin_items.borrow() != items {
            reconcile_sidebar_pin_widgets(&current, &items);
            current.navigation.pin_items.replace(items);
        }
        current.launch_restored(Some(super::startup::Restored::Pins));
    });
}

fn sidebar_pin_publication_is_current(expected_generation: u64, current_generation: u64) -> bool {
    expected_generation == current_generation
}

/// Shows a committed change in the pins' rows, which their menus act on.
pub(crate) fn show_pin_changes(shell: &Shell, changed: &rufin_core::source::feed::Changed) {
    let mut items = shell.navigation.pin_items.borrow_mut();
    let (indices, rows): (Vec<_>, Vec<_>) = items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| Some((index, item.row()?)))
        .unzip();
    let shown = shell
        .navigation
        .pin_changes
        .show(&shell.products.source, &rows, changed, None);
    for (index, row) in shown.states {
        items[indices[index]].shown = Pinned::Row(Box::new(row));
    }
}

/// The music folder a pins read started now counts in.
fn pin_folder(shell: &Shell) -> Option<library::FolderKey> {
    (shell.products.source.selected_library()).and_then(|selected| selected.music_folder_key)
}

pub(crate) fn refresh_sidebar_pins(shell: &Rc<Shell>) {
    shell.navigation.pin_identity.borrow_mut().take();
    request_sidebar_pins(shell);
}

/// Whether the pins read under way already reads what `changed` says. At a launch the feed
/// says the Catalog loaded and the saved library was selected just after the pins were asked
/// for: that read waits for the Catalog and counts in the same music folder, so nothing is
/// read again for either.
pub(crate) fn pins_read_covers(
    shell: &Shell,
    changed: &rufin_core::source::feed::Changed,
    first_pass: bool,
) -> bool {
    use rufin_core::source::feed::Changed;
    let scope_alone = Changed {
        scope: true,
        ..Changed::default()
    };
    shell.navigation.pin_cancellation.borrow().is_some()
        && *shell.navigation.pin_folder.borrow() == pin_folder(shell)
        && (first_pass || *changed == scope_alone)
}

fn sidebar_pin_items(shell: &Shell) -> Vec<SidebarPinItem> {
    shell.navigation.pin_items.borrow().clone()
}

fn reorder_current_sidebar_pin_projection(
    shell: &Rc<Shell>,
    moved: &SidebarPin,
    target: &SidebarPin,
    after: bool,
) {
    let desired = shell.settings.current.borrow().sidebar.pins.clone();
    let (moved_key, target_key) = {
        let mut items = shell.navigation.pin_items.borrow_mut();
        let Some(moved_index) = items.iter().position(|item| item.stored_pin() == *moved) else {
            return;
        };
        let moved_item = items.remove(moved_index);
        let Some(target_index) = items.iter().position(|item| item.stored_pin() == *target) else {
            return;
        };
        let target_key = items[target_index].widget_name();
        let moved_key = moved_item.widget_name();
        items.insert(target_index + usize::from(after), moved_item);
        (moved_key, target_key)
    };
    if let Some(identity) = shell.navigation.pin_identity.borrow_mut().as_mut() {
        *identity = desired;
    }
    reorder_sidebar_pin_widget(
        &shell.navigation_view.normal_nav_pins,
        &moved_key,
        &target_key,
        after,
    );
    reorder_sidebar_pin_widget(
        &shell.navigation_view.compact_nav,
        &moved_key,
        &target_key,
        after,
    );
}

fn reorder_sidebar_pin_widget(
    container: &gtk::Box,
    moved_key: &str,
    target_key: &str,
    after: bool,
) {
    let widgets = keyed_sidebar_pin_widgets(container);
    let (Some(moved), Some(target)) = (widgets.get(moved_key), widgets.get(target_key)) else {
        return;
    };
    let previous = if after {
        Some(target.clone())
    } else {
        let mut previous = target.prev_sibling();
        if previous.as_ref() == Some(moved) {
            previous = moved.prev_sibling();
        }
        previous
    };
    container.reorder_child_after(moved, previous.as_ref());
}

fn reconcile_sidebar_pin_widgets(shell: &Rc<Shell>, items: &[SidebarPinItem]) {
    if items.is_empty() {
        clear_box(&shell.navigation_view.normal_nav_pins);
        remove_sidebar_pin_widgets(&shell.navigation_view.compact_nav);
        update_navigation_selection(shell.as_ref());
        update_sidebar_pin_playback(shell.as_ref());
        return;
    }

    let previous_items = shell
        .navigation
        .pin_items
        .borrow()
        .iter()
        .map(|item| (item.widget_name(), item.clone()))
        .collect::<HashMap<_, _>>();
    let row_changed = |key: &str, item: &SidebarPinItem| {
        previous_items.get(key).is_some_and(|previous| {
            previous.artwork() != item.artwork()
                || previous.name() != item.name()
                || previous.genres() != item.genres()
        })
    };
    let desired_keys = items
        .iter()
        .map(SidebarPinItem::widget_name)
        .collect::<Vec<_>>();

    let normal = &shell.navigation_view.normal_nav_pins;
    let heading = normal
        .first_child()
        .filter(|child| child.has_css_class(SIDEBAR_PINS_HEADING_CLASS))
        .unwrap_or_else(|| {
            let heading = gtk::Label::new(Some(&tr("Saved")));
            heading.add_css_class(SIDEBAR_PINS_HEADING_CLASS);
            heading.set_xalign(0.0);
            normal.prepend(&heading);
            heading.upcast()
        });
    let mut normal_widgets = keyed_sidebar_pin_widgets(normal);
    remove_obsolete_pin_widgets(normal, &normal_widgets, &desired_keys);
    let mut previous = Some(heading);
    for item in items {
        let key = item.widget_name();
        let widget = normal_widgets
            .remove(&key)
            .filter(|widget| {
                if row_changed(&key, item) {
                    normal.remove(widget);
                    false
                } else {
                    true
                }
            })
            .unwrap_or_else(|| sidebar_pin_row(shell, item.clone()).upcast());
        update_sidebar_pin_widget_metadata(&widget, item);
        if widget.parent().is_some() {
            normal.reorder_child_after(&widget, previous.as_ref());
        } else {
            normal.insert_child_after(&widget, previous.as_ref());
        }
        previous = Some(widget);
    }

    let compact = &shell.navigation_view.compact_nav;
    let mut compact_widgets = keyed_sidebar_pin_widgets(compact);
    remove_obsolete_pin_widgets(compact, &compact_widgets, &desired_keys);
    let mut previous = compact_pin_anchor(compact);
    for item in items {
        let key = item.widget_name();
        let widget = compact_widgets
            .remove(&key)
            .filter(|widget| {
                if row_changed(&key, item) {
                    compact.remove(widget);
                    false
                } else {
                    true
                }
            })
            .unwrap_or_else(|| compact_sidebar_pin(shell, item.clone()).upcast());
        if widget.parent().is_some() {
            compact.reorder_child_after(&widget, previous.as_ref());
        } else {
            compact.insert_child_after(&widget, previous.as_ref());
        }
        previous = Some(widget);
    }
    update_navigation_selection(shell.as_ref());
    update_sidebar_pin_playback(shell.as_ref());
}

fn keyed_sidebar_pin_widgets(container: &gtk::Box) -> HashMap<String, gtk::Widget> {
    let mut widgets = HashMap::new();
    let mut child = container.first_child();
    while let Some(widget) = child {
        child = widget.next_sibling();
        if widget.has_css_class(SIDEBAR_PIN_ROW_CLASS) {
            widgets.insert(widget.widget_name().to_string(), widget);
        }
    }
    widgets
}

fn remove_obsolete_pin_widgets(
    container: &gtk::Box,
    widgets: &HashMap<String, gtk::Widget>,
    desired_keys: &[String],
) {
    for (key, widget) in widgets {
        if !desired_keys.contains(key) {
            container.remove(widget);
        }
    }
}

fn remove_sidebar_pin_widgets(container: &gtk::Box) {
    for widget in keyed_sidebar_pin_widgets(container).into_values() {
        container.remove(&widget);
    }
}

fn update_sidebar_pin_widget_metadata(widget: &gtk::Widget, item: &SidebarPinItem) {
    // A station's row is built again when what it shows changes.
    let Some((track_count, duration_seconds)) = item.totals() else {
        return;
    };
    let labels = [
        ("sidebar-pin-title", item.title()),
        ("sidebar-pin-track-count", track_count.to_string()),
        (
            "sidebar-pin-duration",
            format_duration_units(duration_seconds),
        ),
    ];
    if let Some(metadata) = descendant_with_class(widget, "sidebar-pin-metadata") {
        let mut child = metadata.first_child();
        while let Some(item) = child {
            child = item.next_sibling();
            item.set_visible(true);
        }
    }
    for (class, text) in labels {
        if let Some(label) = descendant_with_class(widget, class)
            .and_then(|widget| widget.downcast::<gtk::Label>().ok())
        {
            label.set_text(&text);
        }
    }
}

fn descendant_with_class(widget: &gtk::Widget, class: &str) -> Option<gtk::Widget> {
    let mut child = widget.first_child();
    while let Some(widget) = child {
        child = widget.next_sibling();
        if widget.has_css_class(class) {
            return Some(widget);
        }
        if let Some(descendant) = descendant_with_class(&widget, class) {
            return Some(descendant);
        }
    }
    None
}

fn compact_pin_anchor(container: &gtk::Box) -> Option<gtk::Widget> {
    let mut anchor = None;
    let mut child = container.first_child();
    while let Some(widget) = child {
        child = widget.next_sibling();
        if widget.has_css_class(SIDEBAR_PIN_ROW_CLASS) || widget.has_css_class(SIDEBAR_SPACER_CLASS)
        {
            break;
        }
        anchor = Some(widget);
    }
    anchor
}

fn sidebar_pin_row(shell: &Rc<Shell>, pin: SidebarPinItem) -> gtk::Overlay {
    let title = pin.title();
    let row = gtk::Overlay::new();
    row.add_css_class("nav-button");
    row.add_css_class(SIDEBAR_PIN_ROW_CLASS);
    row.add_css_class(CONTEXT_MENU_HOVER_OWNER_CLASS);
    row.set_overflow(gtk::Overflow::Hidden);
    row.set_widget_name(&pin.widget_name());
    row.set_hexpand(true);
    row.set_width_request(1);

    let activate = gtk::Button::new();
    activate.add_css_class("flat");
    activate.add_css_class("sidebar-pin-activate");
    activate.set_hexpand(true);
    activate.set_width_request(1);
    activate.update_property(&[gtk::accessible::Property::Label(&title)]);

    let content = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    content.set_hexpand(true);
    content.set_width_request(1);
    let cover = pin.cover(shell, SIDEBAR_PIN_COVER_SIZE);
    cover.set_can_target(false);
    content.append(&cover);

    let identity = gtk::Box::new(gtk::Orientation::Vertical, 1);
    identity.set_hexpand(true);
    identity.set_width_request(1);
    identity.set_valign(gtk::Align::Center);
    let title_label = gtk::Label::new(Some(&title));
    title_label.add_css_class("sidebar-pin-title");
    title_label.set_xalign(0.0);
    title_label.set_hexpand(true);
    title_label.set_width_chars(1);
    title_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    let title_row = gtk::Box::new(gtk::Orientation::Horizontal, 5);
    if matches!(&pin.pin, SidebarPin::PlaylistFolder { .. }) {
        title_row.append(&gtk::Image::from_icon_name("rufin-folders-symbolic"));
    }
    title_row.append(&title_label);
    identity.append(&title_row);
    let metadata = match pin.totals() {
        Some((track_count, duration_seconds)) => {
            Some(sidebar_pin_metadata(track_count, duration_seconds))
        }
        None => Some(pin.genres())
            .filter(|genres| !genres.is_empty())
            .map(|genres| {
                let icon = match &pin.shown {
                    Pinned::View(view) if view.list.is_physical_folder() => "rufin-folders-symbolic",
                    Pinned::View(_) => "rufin-filter-symbolic",
                    _ => "rufin-tag-outline-symbolic",
                };
                sidebar_pin_genres(icon, &genres)
            }),
    };
    let source_label = {
        let configured = shell.source.configured.borrow();
        let source_id = match &pin.pin {
            SidebarPin::Playlist { source_id, .. } => {
                Some(source_id.as_ref().map(sources::SourceId::as_str))
            }
            SidebarPin::SmartPlaylist { .. } => Some(None),
            _ => None,
        };
        source_id.map(|source_id| {
            crate::widgets::source_labels::source_display_label(
                configured
                    .sources
                    .iter()
                    .find(|source| Some(source.id.as_str()) == source_id),
            )
        })
    };
    if let (Some(metadata), Some((icon, name))) = (&metadata, source_label) {
        let source = gtk::Image::new();
        crate::widgets::controls::show_icon(&source, &icon);
        source.set_pixel_size(crate::widgets::source_labels::source_icon_pixel_size(
            &icon, 12,
        ));
        source.set_tooltip_text(Some(&name));
        source.update_property(&[gtk::accessible::Property::Label(&name)]);
        metadata.append(&source);
    }
    if let Some(metadata) = &metadata {
        identity.append(metadata);
    }
    content.append(&identity);
    activate.set_child(Some(&content));

    let navigation_shell = Rc::downgrade(shell);
    let opened = pin.clone();
    activate.connect_clicked(move |_| {
        if let Some(shell) = navigation_shell.upgrade() {
            opened.activate(&shell);
        }
    });
    if let Some(target) = pin.playback_target() {
        install_sidebar_pin_double_click(&activate, shell, target);
    }
    row.set_child(Some(&activate));
    install_sidebar_pin_drag(&row, &cover, shell, &pin);
    install_playlist_pin_drop(&row, shell, &pin);

    install_sidebar_pin_middle_click(&row, shell, &pin);
    if let Some(target) = pin.playback_target() {
        let shell = Rc::downgrade(shell);
        install_row_transport_controls(&row, move |placement| {
            if let Some(shell) = shell.upgrade() {
                crate::menus::media_menus::play_target(&shell, &target, placement, false);
            }
        });
    }

    let context_shell = Rc::downgrade(shell);
    let context_pin = pin.clone();
    install_context_menu_openers(
        &row,
        Rc::new(move |target, position| {
            if let Some(shell) = context_shell.upgrade() {
                context_pin.present_context_menu(target, &shell, position);
            }
        }),
    );
    row
}

/// A middle-click on a pin that plays something plays it with the middle-click's choice.
fn install_sidebar_pin_middle_click(row: &gtk::Overlay, shell: &Rc<Shell>, pin: &SidebarPinItem) {
    if let Some(target) = pin.playback_target() {
        super::shortcuts::install_row_middle_click(
            row,
            Rc::downgrade(shell),
            move |shell, placement| {
                crate::menus::media_menus::play_target(&shell, &target, placement, false);
            },
        );
    }
}

fn compact_sidebar_pin(shell: &Rc<Shell>, pin: SidebarPinItem) -> gtk::Overlay {
    let title = pin.title();
    let row = gtk::Overlay::new();
    row.add_css_class("nav-button");
    row.add_css_class(SIDEBAR_PIN_ROW_CLASS);
    row.add_css_class("compact-sidebar-pin");
    row.set_widget_name(&pin.widget_name());
    row.set_halign(gtk::Align::Center);
    row.set_overflow(gtk::Overflow::Hidden);
    row.set_tooltip_text(Some(&title));

    let activate = gtk::Button::new();
    activate.add_css_class("flat");
    activate.add_css_class("compact-sidebar-pin-activate");
    activate.set_tooltip_text(Some(&title));
    activate.update_property(&[gtk::accessible::Property::Label(&title)]);
    let cover = pin.cover(shell, COMPACT_SIDEBAR_PIN_COVER_SIZE);
    cover.set_can_target(false);
    activate.set_child(Some(&cover));
    let navigation_shell = Rc::downgrade(shell);
    let opened = pin.clone();
    activate.connect_clicked(move |_| {
        if let Some(shell) = navigation_shell.upgrade() {
            opened.activate(&shell);
        }
    });
    if let Some(target) = pin.playback_target() {
        install_sidebar_pin_double_click(&activate, shell, target);
    }
    row.set_child(Some(&activate));
    install_sidebar_pin_drag(&row, &cover, shell, &pin);
    install_playlist_pin_drop(&row, shell, &pin);

    install_sidebar_pin_middle_click(&row, shell, &pin);
    if let Some(playback_target) = pin.playback_target() {
        let controls = cover_play_only_hover_controls("Play");
        let play = controls.play.clone();
        play.add_css_class("compact-sidebar-pin-play");
        play.set_tooltip_text(Some(&title));
        let playback_shell = Rc::downgrade(shell);
        play.connect_clicked(move |_| {
            let Some(playback_shell) = playback_shell.upgrade() else {
                return;
            };
            crate::menus::media_menus::play_target(
                &playback_shell,
                &playback_target,
                QueuePlacement::Now,
                false,
            );
        });
        controls.attach(&row);
    }

    let context_shell = Rc::downgrade(shell);
    install_context_menu_openers(
        &row,
        Rc::new(move |target, position| {
            if let Some(shell) = context_shell.upgrade() {
                pin.present_context_menu(target, &shell, position);
            }
        }),
    );
    row
}

fn install_sidebar_pin_drag(
    target: &impl IsA<gtk::Widget>,
    cover: &gtk::Widget,
    shell: &Rc<Shell>,
    pin: &SidebarPinItem,
) {
    // Reordering a pinned album/artist still works, but it carries no media
    // payload to the queue or playlists.
    let playback = pin
        .playback_target()
        .filter(crate::widgets::media_drag::media_target_can_drag);
    let title = pin.title();
    let pin = pin.stored_pin();
    let payload = sidebar_pin_drag_variant(&pin);
    let drag = gtk::DragSource::builder()
        .actions(gtk::gdk::DragAction::COPY | gtk::gdk::DragAction::MOVE)
        .build();
    drag.set_propagation_phase(gtk::PropagationPhase::Capture);
    let preview = MediaDragPreviewBinding::default();
    preview.connect(&drag);
    let cover = cover.downgrade();
    drag.connect_prepare(move |_, _, _| {
        preview.clear();
        let artwork = cover
            .upgrade()
            .map(|cover| gtk::WidgetPaintable::new(Some(&cover)).current_image());
        preview.prepare(title.clone(), artwork);
        let pin_provider = gtk::gdk::ContentProvider::for_value(&payload.to_value());
        Some(match &playback {
            Some(playback) => gtk::gdk::ContentProvider::new_union(&[
                pin_provider,
                media_drag_content_provider(MediaDragSource::capture_target(playback.clone())),
            ]),
            None => pin_provider,
        })
    });
    target.add_controller(drag);

    let drop = gtk::DropTarget::new(glib::Variant::static_type(), gtk::gdk::DragAction::MOVE);
    let shell = Rc::downgrade(shell);
    drop.connect_drop(move |drop, value, _, y| {
        let Some(moved) = sidebar_pin_from_drag_value(value) else {
            return false;
        };
        let Some(shell) = shell.upgrade() else {
            return false;
        };
        let after = drop
            .widget()
            .is_some_and(|widget| y >= f64::from(widget.height()) / 2.0);
        shell.reorder_sidebar_pin(&moved, &pin, after)
    });
    crate::widgets::media_drag::style_order_drop_target(&drop, true, |_| true);
    target.add_controller(drop);
}

fn sidebar_pin_drag_variant(pin: &SidebarPin) -> glib::Variant {
    // A saved list goes as its id, with its name and its list where a station has its
    // source and channel.
    let name = match pin {
        SidebarPin::View { name, .. } => Some(sources::SourceId::new(name.clone())),
        _ => None,
    };
    let channel = match pin {
        SidebarPin::Station { channel, .. } => channel.clone(),
        SidebarPin::View { page, .. } => Some(page.clone()),
        _ => None,
    };
    let (kind, source_id, object_id, album_artist) = match pin {
        SidebarPin::Album {
            source_id,
            album_id,
        } => (0_u8, Some(source_id), album_id, false),
        SidebarPin::Artist {
            source_id,
            artist_id,
            album_artist,
        } => (1, Some(source_id), artist_id, *album_artist),
        SidebarPin::Genre {
            source_id,
            genre_id,
        } => (2, Some(source_id), genre_id, false),
        SidebarPin::Playlist {
            source_id,
            playlist_id,
        } => (3, source_id.as_ref(), playlist_id, false),
        SidebarPin::SmartPlaylist { playlist_id } => (4, None, playlist_id, false),
        SidebarPin::PlaylistFolder { folder_id, smart } => (5, None, folder_id, *smart),
        SidebarPin::Station {
            source_id,
            station_id,
            ..
        } => (6, source_id.as_ref(), station_id, false),
        SidebarPin::View { id, .. } => (7, name.as_ref(), id, false),
    };
    (
        kind,
        source_id.map(ToString::to_string),
        object_id.clone(),
        album_artist,
        channel,
    )
        .to_variant()
}

fn sidebar_pin_from_drag_value(value: &glib::Value) -> Option<SidebarPin> {
    let variant = value.get::<glib::Variant>().ok()?;
    let (kind, source_id, object_id, album_artist, channel) =
        variant.get::<(u8, Option<String>, String, bool, Option<String>)>()?;
    let source_id = source_id.map(sources::SourceId::new);
    match kind {
        0 => Some(SidebarPin::Album {
            source_id: source_id?,
            album_id: object_id,
        }),
        1 => Some(SidebarPin::Artist {
            source_id: source_id?,
            artist_id: object_id,
            album_artist,
        }),
        2 => Some(SidebarPin::Genre {
            source_id: source_id?,
            genre_id: object_id,
        }),
        3 => Some(SidebarPin::Playlist {
            source_id,
            playlist_id: object_id,
        }),
        4 => Some(SidebarPin::SmartPlaylist {
            playlist_id: object_id,
        }),
        5 => Some(SidebarPin::PlaylistFolder {
            folder_id: object_id,
            smart: album_artist,
        }),
        6 => Some(SidebarPin::Station {
            source_id,
            station_id: object_id,
            channel,
        }),
        7 => Some(SidebarPin::View {
            id: object_id,
            name: source_id?.to_string(),
            page: channel?,
        }),
        _ => None,
    }
}

fn install_playlist_pin_drop(
    target: &impl IsA<gtk::Widget>,
    shell: &Rc<Shell>,
    pin: &SidebarPinItem,
) {
    let Some(shown) = pin.row().map(pinned_collection) else {
        return;
    };
    if let SidebarPin::PlaylistFolder { .. } = &pin.pin {
        let folder_key = library::PlaylistFolderKey::from_raw(shown.key);
        let menus = Rc::downgrade(&shell);
        let drop = gtk::DropTarget::new(
            glib::BoxedAnyObject::static_type(),
            gtk::gdk::DragAction::COPY | gtk::gdk::DragAction::MOVE,
        );
        drop.set_preload(true);
        drop.connect_notify_local(Some("value"), move |drop, _| {
            if let Some(source) = drop
                .value()
                .as_ref()
                .and_then(crate::widgets::media_drag::media_drag_source)
                && !crate::menus::playlist_folders::folder_takes_drag(&source)
            {
                drop.reject();
            }
        });
        crate::widgets::media_drag::style_order_drop_target(&drop, false, |_| false);
        drop.connect_drop(move |_, value, _, _| {
            let (Some(menus), Some(source)) = (
                menus.upgrade(),
                crate::widgets::media_drag::media_drag_source(value),
            ) else {
                return false;
            };
            crate::menus::playlist_folders::drop_playlists(&menus, Ok(folder_key), source)
        });
        target.add_controller(drop);
        return;
    }
    if !matches!(pin.pin, SidebarPin::Playlist { .. }) {
        return;
    }
    let playlist_key = library::PlaylistKey::from_raw(shown.key);
    let playlist_name = shown.name.to_owned();
    let drop_target = gtk::DropTarget::new(
        glib::BoxedAnyObject::static_type(),
        gtk::gdk::DragAction::COPY,
    );
    drop_target.connect_accept(|_, drop| {
        let formats = drop.formats();
        // A pin dropped onto another pin reorders it, including playlist pins.
        formats.contains_type(glib::BoxedAnyObject::static_type())
            && !formats.contains_type(glib::Variant::static_type())
    });
    drop_target.set_preload(true);
    drop_target.connect_notify_local(Some("value"), move |drop, _| {
        let Some(value) = drop.value() else { return };
        if media_drag_source(&value).is_none_or(|source| source.is_same_playlist(playlist_key)) {
            drop.reject();
        }
    });
    crate::widgets::media_drag::style_order_drop_target(&drop_target, false, |_| false);
    let shell = Rc::downgrade(shell);
    drop_target.connect_drop(move |_, value, _, _| {
        let Some(shell) = shell.upgrade() else {
            return false;
        };
        let Some(source) = media_drag_source(value) else {
            return false;
        };
        crate::menus::media_menus::add_drag_to_playlist(
            &shell,
            playlist_key,
            playlist_name.clone(),
            source,
        )
    });
    target.add_css_class("media-drop-target");
    target.add_controller(drop_target);
}

/// While a drag of the library is over the sidebar, as a file manager shows its bookmarks: a drop
/// area for a collection no pin keeps yet, and the pins that cannot take the drag dimmed.
pub(super) fn install_sidebar_drop_feedback(shell: &Rc<Shell>) {
    let motion = gtk::DropControllerMotion::new();
    let entered = Rc::downgrade(shell);
    let generation = Rc::new(std::cell::Cell::new(0_u64));
    let entered_generation = Rc::clone(&generation);
    motion.connect_enter(move |motion, _, _| {
        let (Some(shell), Some(drop)) = (entered.upgrade(), motion.drop()) else {
            return;
        };
        // A pin moves among the pins, which all take it.
        if drop.formats().contains_type(glib::Variant::static_type()) {
            return;
        }
        let Some(source) = drop.drag().and_then(|drag| {
            let value = drag
                .content()
                .value(glib::BoxedAnyObject::static_type())
                .ok()?;
            media_drag_source(&value)
        }) else {
            return;
        };
        show_sidebar_drop_feedback(&shell, &source);
        let current = entered_generation.get().wrapping_add(1);
        entered_generation.set(current);
        if let Some(drag) = drop.drag() {
            let weak = Rc::downgrade(&shell);
            let generation = Rc::clone(&entered_generation);
            let clear = Rc::new(move || {
                if generation.get() == current {
                    generation.set(current.wrapping_add(1));
                    if let Some(shell) = weak.upgrade() {
                        clear_sidebar_drop_feedback(&shell);
                    }
                }
            });
            let finished = Rc::clone(&clear);
            drag.connect_dnd_finished(move |_| finished());
            drag.connect_cancel(move |_, _| clear());
        }
    });
    let left = Rc::downgrade(shell);
    motion.connect_leave(move |_| {
        generation.set(generation.get().wrapping_add(1));
        if let Some(shell) = left.upgrade() {
            clear_sidebar_drop_feedback(&shell);
        }
    });
    shell.navigation_view.sidebar_modes.add_controller(motion);
}

fn show_sidebar_drop_feedback(shell: &Rc<Shell>, source: &MediaDragSource) {
    let items = sidebar_pin_items(shell);
    let route = match source {
        MediaDragSource::Target {
            target: PlayTarget::Route(route), ..
        } => Some(route),
        _ => None,
    };
    let new_pin = route.filter(|route| {
        shell.settings.current.borrow().sidebar.pins_visible
            && route.pinned_item(&shell.products.library).is_some()
            && !items
                .iter()
                .any(|item| item.route().as_ref() == Some(*route))
    });
    if let Some(route) = new_pin {
        remove_new_pin_drops(shell);
        let normal = &shell.navigation_view.normal_nav_pins;
        let heading = normal
            .first_child()
            .filter(|child| child.has_css_class(SIDEBAR_PINS_HEADING_CLASS));
        normal.insert_child_after(&new_pin_drop(shell, route, false), heading.as_ref());
        let compact = &shell.navigation_view.compact_nav;
        compact.insert_child_after(
            &new_pin_drop(shell, route, true),
            compact_pin_anchor(compact).as_ref(),
        );
    }
    let takes = |item: &SidebarPinItem| match &item.pin {
        SidebarPin::Playlist { .. } => item
            .row()
            .is_some_and(|row| shell.products.source.takes_tracks(row)),
        SidebarPin::PlaylistFolder { .. } => {
            crate::menus::playlist_folders::folder_takes_drag(source)
        }
        _ => false,
    };
    let taking = items
        .iter()
        .map(|item| (item.widget_name(), takes(item)))
        .collect::<HashMap<_, _>>();
    for container in [
        &shell.navigation_view.normal_nav_pins,
        &shell.navigation_view.compact_nav,
    ] {
        for (name, widget) in keyed_sidebar_pin_widgets(container) {
            // Visual feedback only. Changing sensitivity under an active native
            // drag can invalidate its destination or leave a disabled pin behind.
            if taking.get(&name).copied().unwrap_or(false) {
                widget.remove_css_class("sidebar-drop-unavailable");
            } else {
                widget.add_css_class("sidebar-drop-unavailable");
            }
        }
    }
}

/// Folds the drop area away, which leaves once folded, and lets every pin take drops again.
fn clear_sidebar_drop_feedback(shell: &Shell) {
    for container in [
        &shell.navigation_view.normal_nav_pins,
        &shell.navigation_view.compact_nav,
    ] {
        let mut child = container.first_child();
        while let Some(widget) = child {
            child = widget.next_sibling();
            if let Some(revealer) = widget
                .downcast_ref::<gtk::Revealer>()
                .filter(|revealer| revealer.has_css_class(SIDEBAR_NEW_PIN_CLASS))
            {
                revealer.set_reveal_child(false);
            } else if widget.has_css_class(SIDEBAR_PIN_ROW_CLASS) {
                widget.remove_css_class("sidebar-drop-unavailable");
            }
        }
    }
}

/// Removes drop areas still folding away from an earlier drag.
fn remove_new_pin_drops(shell: &Shell) {
    for container in [
        &shell.navigation_view.normal_nav_pins,
        &shell.navigation_view.compact_nav,
    ] {
        let mut child = container.first_child();
        while let Some(widget) = child {
            child = widget.next_sibling();
            if widget.has_css_class(SIDEBAR_NEW_PIN_CLASS) {
                container.remove(&widget);
            }
        }
    }
}

/// The drop area that pins the collection `route` shows first. It unfolds once shown and
/// leaves its box once folded.
fn new_pin_drop(shell: &Rc<Shell>, route: &Route, compact: bool) -> gtk::Widget {
    let label = tr("Add to Saved");
    let icon = gtk::Image::from_icon_name("rufin-bookmark-symbolic");
    let area = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    area.add_css_class("sidebar-new-pin-area");
    area.update_property(&[gtk::accessible::Property::Label(&label)]);
    if compact {
        area.add_css_class("compact");
        area.set_halign(gtk::Align::Center);
        area.set_size_request(
            COMPACT_SIDEBAR_PIN_COVER_SIZE,
            COMPACT_SIDEBAR_PIN_COVER_SIZE,
        );
        area.set_tooltip_text(Some(&label));
        icon.set_hexpand(true);
        icon.set_pixel_size(COMPACT_NAV_ICON_SIZE);
        area.append(&icon);
    } else {
        icon.set_size_request(SIDEBAR_PIN_COVER_SIZE, SIDEBAR_PIN_COVER_SIZE);
        area.append(&icon);
        let title = gtk::Label::new(Some(&label));
        title.add_css_class("sidebar-pin-title");
        title.set_xalign(0.0);
        title.set_ellipsize(gtk::pango::EllipsizeMode::End);
        area.append(&title);
    }
    let drop = gtk::DropTarget::new(
        glib::BoxedAnyObject::static_type(),
        gtk::gdk::DragAction::COPY,
    );
    crate::widgets::media_drag::style_order_drop_target(&drop, false, |_| false);
    let shell = Rc::downgrade(shell);
    let route = route.clone();
    drop.connect_drop(move |_, _, _, _| {
        let Some(owner) = shell.upgrade() else {
            return false;
        };
        let source = owner.products.source.clone();
        let route = route.clone();
        let task = owner.products.runtime.spawn(async move {
            source
                .route_pin(&route, &library::ReadCancellation::new())
                .await
        });
        let shell = shell.clone();
        glib::spawn_future_local(async move {
            let result = match task.await {
                Ok(read) => read.map_err(|error| error.to_string()),
                Err(error) => Err(error.to_string()),
            };
            let Some(shell) = shell.upgrade() else { return };
            match result {
                Ok(Some(pin)) => shell.pin_sidebar_first(pin),
                Ok(None) => {}
                Err(error) => warn!(%error, "could not read the dropped collection's pin"),
            }
        });
        true
    });
    area.add_controller(drop);
    let revealer = gtk::Revealer::builder()
        .transition_type(gtk::RevealerTransitionType::SlideDown)
        .transition_duration(200)
        .child(&area)
        .build();
    revealer.add_css_class(SIDEBAR_NEW_PIN_CLASS);
    revealer.connect_map(|revealer| revealer.set_reveal_child(true));
    revealer.connect_child_revealed_notify(|revealer| {
        if !revealer.is_child_revealed()
            && !revealer.reveals_child()
            && let Some(parent) = revealer.parent().and_downcast::<gtk::Box>()
        {
            parent.remove(revealer);
        }
    });
    revealer.upcast()
}

fn install_sidebar_pin_double_click(
    target: &impl IsA<gtk::Widget>,
    shell: &Rc<Shell>,
    playback: PlayTarget,
) {
    let click = gtk::GestureClick::new();
    click.set_button(1);
    click.set_propagation_phase(gtk::PropagationPhase::Capture);
    let shell = Rc::downgrade(shell);
    click.connect_pressed(move |gesture, presses, _, _| {
        let Some(shell) = shell.upgrade() else { return };
        if presses >= 2 && presses % 2 == 0 {
            gesture.set_state(gtk::EventSequenceState::Claimed);
            crate::menus::media_menus::play_target(&shell, &playback, QueuePlacement::Now, false);
        }
    });
    target.add_controller(click);
}

/// The line under a pin's title.
fn sidebar_pin_metadata_line() -> gtk::Box {
    let metadata = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    metadata.add_css_class("sidebar-pin-metadata");
    metadata.set_hexpand(true);
    metadata.set_width_request(1);
    metadata.set_valign(gtk::Align::Center);
    metadata.set_overflow(gtk::Overflow::Hidden);
    metadata
}

/// An icon and the text it stands for, which ends in an ellipsis where the line ends.
fn sidebar_pin_metadata_text(icon_name: &str, text: &str, class: &str) -> gtk::Box {
    let item = gtk::Box::new(gtk::Orientation::Horizontal, 3);
    item.add_css_class("sidebar-pin-metadata-item");
    item.set_width_request(1);
    item.set_valign(gtk::Align::Center);
    item.set_overflow(gtk::Overflow::Hidden);

    let icon = gtk::Image::from_icon_name(icon_name);
    icon.add_css_class("sidebar-pin-metadata-icon");
    icon.set_pixel_size(12);
    icon.set_size_request(12, 12);
    icon.set_valign(gtk::Align::Center);
    item.append(&icon);
    let label = gtk::Label::new(Some(text));
    label.add_css_class("sidebar-pin-metadata-label");
    label.add_css_class(class);
    label.set_width_request(1);
    label.set_xalign(0.0);
    label.set_valign(gtk::Align::Center);
    label.set_yalign(0.5);
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    item.append(&label);
    item
}

/// A pinned station's genres, where a collection shows its tracks and length.
fn sidebar_pin_genres(icon: &str, genres: &str) -> gtk::Box {
    let metadata = sidebar_pin_metadata_line();
    metadata.append(&sidebar_pin_metadata_text(
        icon,
        genres,
        "sidebar-pin-genres",
    ));
    metadata
}

fn sidebar_pin_metadata(track_count: u32, duration_seconds: u32) -> gtk::Box {
    let metadata = sidebar_pin_metadata_line();

    let track_metadata = gtk::Box::new(gtk::Orientation::Horizontal, 3);
    track_metadata.add_css_class("sidebar-pin-metadata-item");
    track_metadata.set_valign(gtk::Align::Center);

    let tracks_icon = gtk::Image::from_icon_name("rufin-tracks-symbolic");
    tracks_icon.add_css_class("sidebar-pin-metadata-icon");
    tracks_icon.set_pixel_size(12);
    tracks_icon.set_size_request(12, 12);
    tracks_icon.set_valign(gtk::Align::Center);
    track_metadata.append(&tracks_icon);
    let tracks = gtk::Label::new(Some(&track_count.to_string()));
    tracks.add_css_class("sidebar-pin-metadata-label");
    tracks.add_css_class("sidebar-pin-track-count");
    tracks.set_valign(gtk::Align::Center);
    tracks.set_yalign(0.5);
    track_metadata.append(&tracks);
    metadata.append(&track_metadata);

    metadata.append(&sidebar_pin_metadata_text(
        "rufin-preferences-system-time-symbolic",
        &format_duration_units(duration_seconds),
        "sidebar-pin-duration",
    ));
    metadata
}

/// A pin's widget name. Collection pins use the collection's context id, which plays match.
fn sidebar_pin_route_key(route: &Route) -> Option<String> {
    let id = match route {
        Route::AlbumDetail(_)
        | Route::ArtistDetail(_)
        | Route::AlbumArtistDetail(_)
        | Route::GenreDetail(_)
        | Route::PlaylistDetail(_)
        | Route::SmartPlaylistDetail(_) => CollectionTarget::for_route(route)?.context_id(),
        Route::PlaylistFolder { key, .. } => format!("playlist-folder:{key}"),
        _ => return None,
    };
    Some(format!("sidebar-pin-{id}"))
}

pub(crate) fn sidebar_item_at_position(
    shell: &Shell,
    position: usize,
) -> Option<SidebarRouteItem> {
    sidebar_item_at_position_in(
        &shell.settings.current.borrow().sidebar.route_items,
        position,
    )
}

fn sidebar_item_at_position_in(
    route_items: &[rufin_core::settings::SidebarRouteItemSettings],
    position: usize,
) -> Option<SidebarRouteItem> {
    let item = route_items
        .iter()
        .filter(|entry| entry.visible)
        .nth(position.checked_sub(1)?)?;
    Some(item.item)
}

pub(super) fn activate_sidebar_item(shell: &Rc<Shell>, item: SidebarRouteItem) {
    if shell.navigation_view.split_view.is_collapsed() {
        shell.navigation_view.split_view.set_show_sidebar(false);
    }
    if item == SidebarRouteItem::NowPlaying {
        shell.player_ui.toggle_vinyl_player();
    } else if item == SidebarRouteItem::Folders {
        shell.navigate(shell.remembered_folder_route());
    } else if let Some(route) = rufin_core::route::sidebar_route_descriptor(item).root_route {
        shell.navigate(route);
    }
}

fn rail_button(shell: &Rc<Shell>, item: SidebarRouteItem) -> gtk::Button {
    let descriptor = rufin_core::route::sidebar_route_descriptor(item);
    let button = rail_item_button(descriptor.title, descriptor.icon_name);
    button.add_css_class(sidebar_route_css_class(item));
    button.set_widget_name(descriptor.stable_id);
    let shell = Rc::clone(shell);
    if item == SidebarRouteItem::NowPlaying {
        button.set_tooltip_text(Some(&tr(descriptor.title)));
    }
    button.connect_clicked(move |_| activate_sidebar_item(&shell, item));
    button
}

/// One icon/label layout for navigation entries and stand-alone rail actions.
/// The Now Playing action shares the persisted order but is not a selected library route.
pub(super) fn rail_item_button(title: &str, icon_name: &str) -> gtk::Button {
    let button = gtk::Button::new();
    button.add_css_class("nav-button");
    button.add_css_class("flat");
    button.add_css_class("rail-button");
    let accessible_label = tr(title);
    button.update_property(&[gtk::accessible::Property::Label(&accessible_label)]);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
    content.set_halign(gtk::Align::Center);
    let icon = gtk::Image::from_icon_name(icon_name);
    icon.add_css_class("nav-icon");
    icon.set_pixel_size(COMPACT_NAV_ICON_SIZE);
    icon.set_size_request(COMPACT_NAV_ICON_SIZE, COMPACT_NAV_ICON_SIZE);
    icon.set_halign(gtk::Align::Center);
    icon.set_valign(gtk::Align::Center);
    content.append(&icon);
    let text = gtk::Label::new(Some(&compact_sidebar_label_text(title)));
    configure_rail_label(&text);
    content.append(&text);
    button.set_child(Some(&content));
    button
}

pub(super) fn compact_sidebar_label_text(label: &str) -> String {
    let translated = tr(label);
    let compact = {
        let words = translated.split_whitespace().collect::<Vec<_>>();
        if words.len() == 2 {
            Some(format!("{}\n{}", words[0], words[1]))
        } else {
            None
        }
    };
    compact.unwrap_or(translated)
}

fn configure_rail_label(label: &gtk::Label) {
    configure_sidebar_entry_label(label);
    label.set_xalign(0.5);
    label.set_justify(gtk::Justification::Center);
    label.set_lines(2);
    label.set_wrap(true);
    label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    label.set_width_request(COMPACT_RAIL_LABEL_WIDTH);
    label.set_size_request(COMPACT_RAIL_LABEL_WIDTH, -1);
    label.set_width_chars(1);
    label.set_max_width_chars(COMPACT_RAIL_LABEL_WIDTH_CHARS);
}

fn configure_sidebar_entry_label(label: &gtk::Label) {
    label.add_css_class("sidebar-entry-label");
    label.set_xalign(0.0);
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
}

fn sidebar_route_css_class(item: rufin_core::settings::SidebarRouteItem) -> &'static str {
    use rufin_core::settings::SidebarRouteItem;
    match item {
        SidebarRouteItem::Home => "nav-route-home",
        SidebarRouteItem::Search => "nav-route-search",
        SidebarRouteItem::Favorites => "nav-route-favorites",
        SidebarRouteItem::Albums => "nav-route-albums",
        SidebarRouteItem::Tracks => "nav-route-tracks",
        SidebarRouteItem::Artists => "nav-route-artists",
        SidebarRouteItem::AlbumArtists => "nav-route-album-artists",
        SidebarRouteItem::Genres => "nav-route-genres",
        SidebarRouteItem::Moods => "nav-route-moods",
        SidebarRouteItem::History => "nav-route-history",
        SidebarRouteItem::Folders => "nav-route-folders",
        SidebarRouteItem::Playlists => "nav-route-playlists",
        SidebarRouteItem::SmartPlaylists => "nav-route-smart-playlists",
        SidebarRouteItem::Radio => "nav-route-radio",
        SidebarRouteItem::NowPlaying => "nav-route-now-playing",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freequency_sidebar_position_uses_visible_configured_route_order() {
        let mut items = rufin_core::settings::SidebarRouteItem::all()
            .into_iter()
            .map(|item| rufin_core::settings::SidebarRouteItemSettings {
                item,
                visible: true,
            })
            .collect::<Vec<_>>();
        items[1].visible = false;
        assert_eq!(sidebar_item_at_position_in(&items, 1), Some(SidebarRouteItem::Home));
        assert_eq!(
            sidebar_item_at_position_in(&items, 2),
            Some(SidebarRouteItem::Favorites)
        );
    }

    #[test]
    fn freequency_sidebar_default_digit_order_ignores_dividers_and_hidden_routes() {
        use SidebarRouteItem::*;
        let mut settings = rufin_core::settings::SidebarSettings::default();
        let expected = [NowPlaying, Favorites, Artists, Albums, Tracks, Genres,
            Radio, Playlists, History, Folders];
        for (index, item) in expected.into_iter().enumerate() {
            assert_eq!(sidebar_item_at_position_in(&settings.route_items, index + 1), Some(item));
        }
        settings.set_route_separator_before(Albums, true);
        settings.set_route_visible(Radio, false);
        assert_eq!(sidebar_item_at_position_in(&settings.route_items, 7), Some(Playlists));
        assert_eq!(sidebar_item_at_position_in(&settings.route_items, 10), None);
    }

    #[test]
    fn freequency_sidebar_now_playing_follows_reordered_visible_position() {
        let mut settings = rufin_core::settings::SidebarSettings::default();
        settings.route_items = SidebarRouteItem::all().into_iter().map(|item|
            rufin_core::settings::SidebarRouteItemSettings { item, visible: item != SidebarRouteItem::Search }
        ).collect();
        assert!(settings.reorder_route(SidebarRouteItem::NowPlaying, SidebarRouteItem::Home, false));
        assert_eq!(sidebar_item_at_position_in(&settings.route_items, 1), Some(SidebarRouteItem::NowPlaying));
        assert_eq!(sidebar_item_at_position_in(&settings.route_items, 2), Some(SidebarRouteItem::Home));
        assert!(rufin_core::route::sidebar_route_descriptor(SidebarRouteItem::NowPlaying).root_route.is_none());
        assert!(settings.set_route_visible(SidebarRouteItem::NowPlaying, false));
        assert_eq!(sidebar_item_at_position_in(&settings.route_items, 1), Some(SidebarRouteItem::Home));
        assert_eq!(sidebar_item_at_position_in(&settings.route_items, 0), None);
        assert_eq!(sidebar_item_at_position_in(&settings.route_items, 100), None);
    }

    #[test]
    fn descriptor_ids_preserve_sidebar_settings_serialization() {
        for item in SidebarRouteItem::all() {
            let value = serde_json::to_value(item).expect("sidebar item serializes");
            assert_eq!(
                value.as_str(),
                Some(rufin_core::route::sidebar_route_descriptor(item).stable_id)
            );
            assert_eq!(
                serde_json::from_value::<SidebarRouteItem>(value)
                    .expect("sidebar item deserializes"),
                item
            );
        }
    }

    #[test]
    fn nested_routes_leave_root_sidebar_items_unselected() {
        let routes = [
            Route::AlbumDetail("rufin:album".to_string()),
            Route::ArtistDetail("rufin:artist".to_string()),
            Route::AlbumArtistTracks("rufin:artist".to_string()),
            Route::GenreDetail(library::GenreKey::from_raw(1)),
            Route::MoodDetail(library::MoodKey::from_raw(1)),
            Route::Folders {
                path: vec![rufin_core::route::FolderPathItem {
                    id: String::new(),
                    name: String::new(),
                }],
            },
            Route::PlaylistDetail(library::PlaylistKey::from_raw(1)),
            Route::SmartPlaylistDetail(library::SmartPlaylistKey::from_raw(1)),
        ];
        for route in routes {
            assert!(SidebarRouteItem::all().into_iter().all(|item| {
                rufin_core::route::sidebar_route_descriptor(item).root_route.as_ref() != Some(&route)
            }));
        }
    }

    #[test]
    fn stale_sidebar_pin_reads_cannot_replace_current_rows() {
        assert!(sidebar_pin_publication_is_current(2, 2));
        assert!(!sidebar_pin_publication_is_current(1, 2));
    }
}

pub(super) fn install_mouse_history_buttons(shell: &Rc<Shell>) {
    let click = gtk::GestureClick::new();
    click.set_button(0);
    click.set_propagation_phase(gtk::PropagationPhase::Capture);

    let history_shell = Rc::clone(shell);
    click.connect_pressed(move |click, _, _, _| match click.current_button() {
        MOUSE_BACK_BUTTON => {
            click.set_state(gtk::EventSequenceState::Claimed);
            history_shell.go_back();
        }
        MOUSE_FORWARD_BUTTON => {
            click.set_state(gtk::EventSequenceState::Claimed);
            history_shell.go_forward();
        }
        _ => {}
    });

    shell.chrome.window.add_controller(click);
}
