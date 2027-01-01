use crate::shell::shell::Shell;
use crate::shell::shell::layout::{ActiveLayoutProfile, resolve_layout};
use adw::prelude::*;
use localization::tr;
use rufin_core::settings::RightSidebarMode;
use rufin_core::settings::{
    Settings,
    right_panel::{RightPanelSettings, SidebarPanel},
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

struct PanelControls {
    root: gtk::Box,
    up: gtk::Button,
    down: gtk::Button,
}

impl PanelControls {
    fn new() -> Self {
        let resource = "player/sidebar_controls.ui";
        let builder = crate::ui_resource::builder(resource);
        crate::objects!(builder, resource, {
            controls: gtk::Box,
            up: gtk::Button,
            down: gtk::Button,
        });
        Self {
            root: controls,
            up,
            down,
        }
    }
}

/// The existing sidebar queue is borrowed by this presentation, not cloned.
struct FloatingQueue {
    popover: gtk::Popover,
    host: gtk::Box,
    closing: Cell<bool>,
}

/// The right panel: the window's split, slot and resize handle, and the queue, lyrics and
/// visualizer inside it.
pub struct RightPanelWidgets {
    pub(crate) right_split: gtk::Paned,
    pub(crate) right_panel_slot: gtk::ScrolledWindow,
    pub(crate) right_resize_handle: gtk::Box,
    pub root: gtk::Box,
    /// The sidebar's queue panel.
    pub(crate) queue: Rc<crate::player::queue_panel::QueuePanel>,
    /// In a room, its chat, which either queue panel's Chat tab shows.
    pub(crate) room_chat: crate::player::room_chat::RoomChat,
    /// The queues kept before, which either queue panel's Queues tab shows.
    pub(crate) history: crate::player::queue_history::QueueHistoryPage,
    pub lyrics_host: gtk::Box,
    pub(super) artist_banner: gtk::Box,
    pub(super) artist_name: gtk::Label,
    lyrics_header: gtk::Box,
    lyrics_header_owner: crate::widgets::layout::AllocationOwner,
    lyrics_header_fallback: gtk::Label,
    lyrics_more: gtk::MenuButton,
    lyrics_overflow: gtk::Box,
    sidebar_settings: gtk::MenuButton,
    artist_tile: crate::widgets::artwork::ArtworkTile,
    lyrics_layer: gtk::Overlay,
    artist_background: gtk::Picture,
    artist_preview: gtk::Picture,
    artist_background_frame: crate::widgets::artwork::artist_frame::ArtistFrame,
    artist_preview_frame: crate::widgets::artwork::artist_frame::ArtistFrame,
    artist_photo_menu: gtk::MenuButton,
    artist_identity: RefCell<Option<(String, bool)>>,
    artist_context: RefCell<Option<crate::library::artist_photo::LyricsMediaContext>>,
    artist_context_track: RefCell<Option<String>>,
    artist_gallery_cursor: RefCell<crate::library::artist_photo::GalleryCycleCursor>,
    artist_generation: Cell<u64>,
    pub visualizer_settings: gtk::Button,
    pub visualizer_visible: Cell<bool>,
    /// A video's picture, which plays where the visualizer sits, under its subtitle and
    /// its fullscreen button.
    pub(super) video: gtk::Overlay,
    pub(super) picture: gtk::Picture,
    /// The picture's fullscreen button, over whatever else lies on the picture's panel.
    pub(super) video_osd: gtk::Box,
    pub(super) video_fullscreen: gtk::Button,
    visualizer_controls: gtk::Box,
    modules: [gtk::Overlay; 3],
    controls: [(SidebarPanel, PanelControls); 2],
    splits: RefCell<Vec<gtk::Paned>>,
    visible_panels: RefCell<Vec<SidebarPanel>>,
    combined: Cell<bool>,
    floating_queue: RefCell<Option<FloatingQueue>>,
    // None until the first usable library layout: do not open a surprise
    // popover at startup when the saved right sidebar is unavailable.
    queue_open: Cell<Option<bool>>,
    queue_pin: gtk::Button,
    queue_sync_pending: Cell<bool>,
    pub(super) queue_scroll_top: Cell<Option<usize>>,
}

pub(crate) fn build_right_panel(
    visualizer_area: &crate::player::visualizer::Visualizer,
    settings: &Settings,
    right_split: gtk::Paned,
    right_panel_slot: gtk::ScrolledWindow,
    right_resize_handle: gtk::Box,
) -> RightPanelWidgets {
    let resource = "player/right_panel.ui";
    crate::widgets::layout::AllocationOwner::static_type();
    let builder = crate::ui_resource::builder(resource);
    crate::objects!(builder, resource, {
        root: gtk::Box,
        queue_region: gtk::Overlay,
        queue_chat: gtk::Box,
        chat_scroller: gtk::ScrolledWindow,
        chat_lines: gtk::ListBox,
        chat_entry: gtk::Entry,
        chat_send: gtk::Button,
        media_overlay: gtk::Overlay,
        lyrics_host: gtk::Box,
        visualizer_module: gtk::Overlay,
        visualizer_controls: gtk::Box,
        visualizer_settings: gtk::Button,
    });
    let picture = gtk::Picture::builder()
        .content_fit(gtk::ContentFit::Contain)
        .can_shrink(true)
        .build();
    picture.update_property(&[gtk::accessible::Property::Label(&tr("Video"))]);
    let video = gtk::Overlay::builder()
        .child(&picture)
        .visible(false)
        .css_classes(["sidebar-video"])
        .build();
    // FREEQUENCY: the artist's own artwork, not the album cover, above the lyrics.
    let artist_banner = gtk::Box::new(gtk::Orientation::Vertical, 5);
    artist_banner.set_visible(false);
    artist_banner.set_margin_top(8);
    artist_banner.set_margin_bottom(6);
    artist_banner.add_css_class("freequency-artist-card");
    let artist_tile = crate::widgets::artwork::ArtworkTile::new(720);
    artist_tile.widget().set_halign(gtk::Align::Center);
    artist_tile.widget().set_visible(false);
    let artist_name = gtk::Label::new(None);
    artist_name.set_ellipsize(gtk::pango::EllipsizeMode::End);
    artist_name.set_max_width_chars(30);
    artist_name.add_css_class("heading");
    // Hidden source tile; visible portraits share its decoded animation.
    artist_banner.append(&artist_tile.widget());
    let artist_preview = gtk::Picture::builder().content_fit(gtk::ContentFit::Cover)
        .can_shrink(true).height_request(138).visible(false).build();
    let preview_layer = gtk::Overlay::new();
    preview_layer.set_child(Some(&artist_preview));
    let artist_preview_frame = crate::widgets::artwork::artist_frame::ArtistFrame::attach(&preview_layer, &artist_preview);
    artist_banner.append(&preview_layer);
    let artist_photo_menu = gtk::MenuButton::builder().icon_name("rufin-image-x-generic-symbolic")
        .tooltip_text("Imagem do artista").has_frame(false).build();
    // The header belongs to the module, not the optional portrait. It remains
    // available without an identified artist, during video and in combined mode.
    let lyrics_header = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    lyrics_header.set_hexpand(true);
    lyrics_header.add_css_class("freequency-module-header");
    lyrics_header.add_css_class("freequency-lyrics-header");
    artist_name.set_hexpand(true);
    artist_name.set_xalign(0.0);
    artist_name.set_visible(false);
    let lyrics_header_fallback = gtk::Label::new(Some(&tr("Lyrics")));
    lyrics_header_fallback.set_xalign(0.0);
    lyrics_header_fallback.set_ellipsize(gtk::pango::EllipsizeMode::End);
    lyrics_header_fallback.set_hexpand(true);
    lyrics_header_fallback.add_css_class("heading");
    artist_photo_menu.set_visible(false);
    artist_photo_menu.add_css_class("freequency-header-icon");
    lyrics_header.append(&artist_name);
    lyrics_header.append(&lyrics_header_fallback);
    lyrics_header.append(&artist_photo_menu);
    let lyrics_header_owner = crate::widgets::layout::allocation_owner(&lyrics_header, |_, _| {});
    lyrics_host.append(&lyrics_header_owner);
    lyrics_host.append(&artist_banner);

    let lyrics_more = gtk::MenuButton::builder()
        .icon_name("rufin-view-more-symbolic")
        .tooltip_text(tr("More"))
        .has_frame(false)
        .css_classes(["freequency-header-icon"])
        .build();
    lyrics_more.update_property(&[gtk::accessible::Property::Label(&tr("More"))]);
    let lyrics_overflow = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    lyrics_overflow.add_css_class("freequency-lyrics-overflow");
    let popup = gtk::Popover::new();
    popup.set_child(Some(&lyrics_overflow));
    lyrics_more.set_popover(Some(&popup));
    let (lyrics_layer, artist_background, artist_background_frame) = artist_lyrics_layer(&lyrics_host);
    // Each module clips its own content. Only the split owns the divider region.
    media_overlay.add_overlay(visualizer_area);
    media_overlay.add_overlay(&video);
    media_overlay.add_overlay(&lyrics_layer);
    let (video_osd, video_fullscreen) = crate::player::video_fullscreen::build_osd(true);
    media_overlay.add_overlay(&video_osd);
    // No controls hidden under an opaque hover-only overlay: the global
    // collapse action must always be available when this is the first module.
    visualizer_controls.remove_css_class("lyrics-controls");
    visualizer_controls.remove_css_class("lyrics-top-controls");
    visualizer_controls.add_css_class("freequency-module-header");
    visualizer_module.add_overlay(&visualizer_controls);
    let controls =
        [SidebarPanel::Lyrics, SidebarPanel::Visualizer].map(|panel| (panel, PanelControls::new()));
    visualizer_controls.prepend(&controls[1].1.root);
    lyrics_overflow.append(&controls[0].1.root);
    let queue = Rc::new(crate::player::queue_panel::QueuePanel::new(true));
    queue.connect();
    let queue_pin = gtk::Button::builder()
        .icon_name("rufin-view-pin-symbolic")
        .has_frame(false)
        .build();
    queue.tabs_header.append(&queue_pin);
    queue_region.set_child(Some(&queue.root));
    let history = crate::player::queue_history::QueueHistoryPage::new(&builder, resource);
    let room_chat = crate::player::room_chat::RoomChat::new(
        queue_chat,
        chat_scroller,
        chat_lines,
        chat_entry,
        chat_send,
    );
    // One settings action follows the first visible module, just like collapse.
    let sidebar_settings = gtk::MenuButton::builder()
        .icon_name("rufin-preferences-system-symbolic")
        .tooltip_text(tr("Settings"))
        .has_frame(false)
        .halign(gtk::Align::End)
        .css_classes(["freequency-header-icon"])
        .build();
    sidebar_settings.update_property(&[gtk::accessible::Property::Label(&tr("Settings"))]);
    // Fallback for a visible right sidebar with no enabled modules yet.
    root.append(&sidebar_settings);
    right_panel_slot.set_child(Some(&root));
    RightPanelWidgets {
        right_split,
        right_panel_slot,
        right_resize_handle,
        root,
        queue,
        room_chat,
        history,
        lyrics_host,
        artist_banner,
        artist_name,
        lyrics_header,
        lyrics_header_owner,
        lyrics_header_fallback,
        lyrics_more,
        lyrics_overflow,
        sidebar_settings,
        artist_tile,
        lyrics_layer,
        artist_background,
        artist_preview,
        artist_background_frame,
        artist_preview_frame,
        artist_photo_menu,
        artist_identity: RefCell::new(None),
        artist_context: RefCell::new(None),
        artist_context_track: RefCell::new(None),
        artist_gallery_cursor: RefCell::new(Default::default()),
        artist_generation: Cell::new(0),
        visualizer_settings,
        visualizer_visible: Cell::new(settings.visualizer_panel_visible),
        video,
        picture,
        video_osd,
        video_fullscreen,
        visualizer_controls,
        modules: [queue_region, media_overlay, visualizer_module],
        controls,
        splits: RefCell::new(Vec::new()),
        visible_panels: RefCell::new(Vec::new()),
        combined: Cell::new(true),
        floating_queue: RefCell::new(None),
        queue_open: Cell::new(None),
        queue_pin,
        queue_sync_pending: Cell::new(false),
        queue_scroll_top: Cell::new(None),
    }
}

/// The order already excludes hidden modules and accounts for combined mode.
fn collapse_header_panel(order: &[SidebarPanel]) -> Option<SidebarPanel> {
    order.first().copied()
}

/// Keep destination preference separate from session visibility.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum QueuePresentation { Closed, Sidebar, Floating }
fn queue_presentation(open: bool, pinned: bool, sidebar_available: bool) -> QueuePresentation {
    if !open { QueuePresentation::Closed }
    else if pinned && sidebar_available { QueuePresentation::Sidebar }
    else { QueuePresentation::Floating }
}
fn sidebar_queue_visible(pinned: bool, floating: bool, opened: bool) -> bool {
    pinned && !floating && opened
}

fn floating_queue_size(window_width: i32, room_above: i32) -> (i32, i32) {
    ((window_width - 24).clamp(1, 400), (room_above - 24).clamp(1, 480))
}

impl RightPanelWidgets {
    pub fn attach_lyrics_pane(&self, pane: &crate::player::lyrics::LyricsPane) {
        self.lyrics_host.append(pane.widget());
        pane.mount_sidebar_tools(
            &self.lyrics_header,
            &self.artist_photo_menu,
            &self.lyrics_more,
            &self.lyrics_overflow,
            &self.lyrics_header_owner,
        );
    }

    /// Keep one action attached to the first actual module in the saved order.
    /// The full right sidebar may also be empty (all modules disabled).
    fn place_sidebar_settings(&self, order: &[SidebarPanel]) {
        let host = match collapse_header_panel(order) {
            Some(SidebarPanel::Lyrics) => &self.lyrics_header,
            Some(SidebarPanel::Queue) => &self.queue.tabs_header,
            Some(SidebarPanel::Visualizer) => &self.visualizer_controls,
            None => &self.root,
        };
        if self.sidebar_settings.parent().as_ref() == Some(host.upcast_ref())
        {
            return;
        }
        self.sidebar_settings.popdown();
        if let Some(previous) = self.sidebar_settings.parent().and_downcast::<gtk::Box>() {
            previous.remove(&self.sidebar_settings);
        }
        host.append(&self.sidebar_settings);
    }

    fn rebuild(
        &self,
        settings: &RightPanelSettings,
        combined_height: Option<i32>,
        lyrics_visible: bool,
        visualizer: &crate::player::visualizer::Visualizer,
    ) {
        let order = settings.visible_panels(
            lyrics_visible,
            self.visualizer_visible.get() || self.video.is_visible(),
        );
        let combined = settings.combined;
        if *self.visible_panels.borrow() == order && self.combined.get() == combined {
            self.place_sidebar_settings(&order);
            return;
        }
        // Retain the modules and their content while replacing only the split structure.
        for split in self.splits.borrow_mut().drain(..) {
            split.set_start_child(gtk::Widget::NONE);
            split.set_end_child(gtk::Widget::NONE);
        }
        while let Some(child) = self.root.first_child() {
            self.root.remove(&child);
        }
        if self.combined.replace(combined) != combined {
            let from = if combined {
                SidebarPanel::Visualizer
            } else {
                SidebarPanel::Lyrics
            };
            let to = if combined {
                SidebarPanel::Lyrics
            } else {
                SidebarPanel::Visualizer
            };
            self.modules[from.index()].remove_overlay(visualizer);
            self.modules[from.index()].remove_overlay(&self.video);
            self.modules[to.index()].add_overlay(visualizer);
            self.modules[to.index()].add_overlay(&self.video);
            if combined {
                // Lyrics and their controls stay above the visualizer.
                self.modules[to.index()].remove_overlay(&self.lyrics_layer);
                self.modules[to.index()].add_overlay(&self.lyrics_layer);
            } else {
                self.modules[to.index()].remove_overlay(&self.visualizer_controls);
                self.modules[to.index()].add_overlay(&self.visualizer_controls);
            }
            self.modules[from.index()].remove_overlay(&self.video_osd);
            self.modules[to.index()].add_overlay(&self.video_osd);
        }
        for (panel, controls) in &self.controls {
            let position = order.iter().position(|candidate| candidate == panel);
            controls
                .up
                .set_sensitive(position.is_some_and(|index| index > 0));
            controls
                .down
                .set_sensitive(position.is_some_and(|index| index + 1 < order.len()));
        }
        let heights = [
            0,
            if combined {
                combined_height
            } else {
                settings.lyrics_height
            }
            .filter(|height| *height > 0)
            .unwrap_or(300),
            settings
                .visualizer_height
                .filter(|height| *height > 0)
                .unwrap_or(300),
        ];
        // Nest toward the queue. Changes to an outer divider then reach its
        // nearest neighbor, while window resizing still gives space to the queue.
        let queue_last = order.last() == Some(&SidebarPanel::Queue);
        let mut traversal = order.clone();
        if !queue_last {
            traversal.reverse();
        }
        let Some(first) = traversal.first() else {
            self.place_sidebar_settings(&order);
            self.visible_panels.replace(order);
            return;
        };
        let mut child: gtk::Widget = self.modules[first.index()].clone().upcast();
        let mut remainder = vec![*first];
        for panel in traversal.iter().skip(1) {
            let resource = "player/sidebar_split.ui";
            let builder = crate::ui_resource::builder(resource);
            crate::objects!(builder, resource, { split: gtk::Paned });
            if queue_last {
                split.set_start_child(Some(&child));
                split.set_end_child(Some(&self.modules[panel.index()]));
            } else {
                split.set_start_child(Some(&self.modules[panel.index()]));
                split.set_end_child(Some(&child));
            }
            let start_fills = !queue_last && *panel == SidebarPanel::Queue;
            let end_fills = queue_last || remainder.contains(&SidebarPanel::Queue);
            split.set_resize_start_child(!end_fills);
            split.set_resize_end_child(end_fills);
            // The queue's tabs and count row keep their height: its list gives way, and the
            // divider stops there.
            let start_has_queue = if queue_last {
                remainder.contains(&SidebarPanel::Queue)
            } else {
                *panel == SidebarPanel::Queue
            };
            let end_has_queue = if queue_last {
                *panel == SidebarPanel::Queue
            } else {
                remainder.contains(&SidebarPanel::Queue)
            };
            split.set_shrink_start_child(!start_has_queue);
            split.set_shrink_end_child(!end_has_queue);
            let start_height = heights[panel.index()];
            let end_height: i32 = remainder.iter().map(|panel| heights[panel.index()]).sum();
            let inner_dividers = remainder.len().saturating_sub(1) as i32;
            let weak = split.downgrade();
            let restored = Cell::new(false);
            child = crate::widgets::layout::allocation_owner(&split, move |_, height| {
                if restored.replace(true) {
                    return;
                }
                if let Some(split) = weak.upgrade() {
                    // Restore from the real allocation, including native divider thickness.
                    let divider = split
                        .first_child()
                        .and_then(|child| {
                            std::iter::successors(Some(child), gtk::Widget::next_sibling)
                                .find(|child| child.css_name() == "separator")
                        })
                        .map_or(0, |handle| handle.measure(gtk::Orientation::Vertical, -1).1);
                    let available = (height - divider).max(0);
                    let position = if queue_last {
                        end_height + inner_dividers * divider
                    } else if start_fills {
                        available - end_height - inner_dividers * divider
                    } else {
                        start_height
                    };
                    split.set_position(position.clamp(0, available));
                }
            })
            .upcast();
            self.splits.borrow_mut().push(split);
            remainder.insert(0, *panel);
        }
        self.root.append(&child);
        self.place_sidebar_settings(&order);
        self.visible_panels.replace(order);
    }
}

/// A separate portrait and the integrated background are mutually exclusive.
fn artist_lyrics_visibility(
    lyrics_visible: bool, has_image: bool, video: bool,
    above: bool, background: bool,
) -> (bool, bool) {
    // A radio stream or an unlinked track may have fallback artwork without
    // a library artist identity. Presentation follows the image, not the name.
    let separate = lyrics_visible && has_image && !video && above;
    let integrated = lyrics_visible && has_image && !video && !above && background;
    (separate, integrated)
}

/// A photo behind the lyrics; its own size must never change the pane's allocation.
pub(super) fn artist_lyrics_layer(content: &gtk::Box) -> (gtk::Overlay, gtk::Picture, crate::widgets::artwork::artist_frame::ArtistFrame) {
    let layer = gtk::Overlay::builder().hexpand(true).vexpand(true)
        .overflow(gtk::Overflow::Hidden).build();
    // The content determines the natural size. The photo is drawn beneath it.
    let picture = gtk::Picture::builder().content_fit(gtk::ContentFit::Cover)
        .can_shrink(true).can_target(false).opacity(0.38).visible(false).build();
    layer.set_child(Some(&gtk::Box::new(gtk::Orientation::Vertical, 0)));
    layer.add_overlay(&picture);
    layer.set_measure_overlay(&picture, false);
    let frame = crate::widgets::artwork::artist_frame::ArtistFrame::attach(&layer, &picture);
    layer.add_overlay(content);
    layer.set_measure_overlay(content, true);
    (layer, picture, frame)
}

impl crate::player::PlayerUi {
    pub(crate) fn refresh_freequency_artist_photo(&self) {
        let Some(shell) = self.shell() else { return };
        let settings = shell.settings.current.borrow();
        let panel = &self.right_panel;
        let mut framing = panel.artist_identity.borrow().as_ref().map(|(uri, album_artist)| {
            settings.appearance.artist_framing(&crate::library::artist_photo::key(uri, *album_artist),
                rufin_core::settings::app::ArtistMediaArea::Lyrics)
        }).unwrap_or_default();
        if settings.application.decorative_motion_reduced() { framing.blur = 0; }
        panel.artist_preview_frame.set_framing(framing);
        panel.artist_background_frame.set_framing(framing);
        self.views.fullscreen_player.artist_lyrics_frame.set_framing(framing);
        let has_image = panel.artist_background.paintable().is_some();
        let video = panel.video.is_visible();
        let lyrics_visible = self.lyrics.panel_visible.get();
        let show_identity = lyrics_visible && !panel.artist_name.text().is_empty() && !video;
        panel.artist_name.set_visible(show_identity);
        panel.artist_photo_menu.set_visible(show_identity);
        panel.lyrics_header_fallback.set_visible(!show_identity);
        panel.lyrics_header_fallback.set_text(&tr(if lyrics_visible {
            "Lyrics"
        } else {
            "Visualizer"
        }));
        let (show_preview, background_visible) = artist_lyrics_visibility(
            lyrics_visible, has_image, video,
            settings.appearance.freequency_artist_above,
            settings.appearance.freequency_artist_background,
        );
        panel.artist_banner.set_visible(show_preview);
        panel.artist_preview.set_visible(show_preview);
        panel.artist_background.set_visible(background_visible);
        let background_alpha = if panel.artist_background_frame.active() {
            panel.artist_background_frame.opacity()
        } else {
            panel.artist_background.opacity()
        };
        let motion_material = lyrics_visible && background_visible
            && settings.appearance.freequency_artist_motion
            && !settings.application.decorative_motion_reduced()
            && panel.artist_tile.is_animated();
        shell.set_right_sidebar_artist_material(
            motion_material.then_some((background_alpha.clamp(0.0, 1.0) * 100.0).round() as u8),
        );
        self.views.fullscreen_player.artist_lyrics_background.set_visible(
            has_image && settings.appearance.freequency_artist_background);
    }

    fn apply_artist_photo(&self, photo: Option<&gtk::gdk::Paintable>) {
        let panel = &self.right_panel;
        panel.artist_background.set_paintable(photo);
        panel.artist_preview.set_paintable(photo);
        self.views.fullscreen_player.artist_lyrics_background.set_paintable(photo);
        self.refresh_freequency_artist_photo();
    }

    pub(crate) fn reload_freequency_artist(self: &Rc<Self>) {
        self.right_panel.artist_identity.borrow_mut().take();
        self.right_panel.artist_context.borrow_mut().take();
        self.right_panel.artist_context_track.borrow_mut().take();
        self.right_panel.artist_generation.set(
            self.right_panel.artist_generation.get().wrapping_add(1));
        if let Some(shell) = self.shell() {
            shell.artwork.clear_artwork_tile(&self.right_panel.artist_tile);
        }
        self.apply_artist_photo(None);
        let current = self.selected_playback().as_deref().cloned();
        self.update_freequency_artist(current.as_ref());
    }

    pub(super) fn update_freequency_artist(self: &Rc<Self>, player: Option<&playback::PlaybackView>) {
        let Some(shell) = self.shell() else { return };
        let panel = &self.right_panel;
        let track = player.and_then(|p| p.transport.current.as_ref()).map(|c| &c.row.track);
        let artist_text = track.map(|t| t.metadata.artist.as_str()).unwrap_or("");
        panel.artist_name.set_text(artist_text);
        self.refresh_freequency_artist_photo();
        let identity = track.and_then(|t| {
            t.links.artists.first().map(|a| (a.media_uri.clone(), false))
                .or_else(|| t.links.album_artists.first().map(|a| (a.media_uri.clone(), true)))
        });
        let context = track.map(|track| {
            let mut context = crate::library::artist_photo::LyricsMediaContext::for_track(&shell, track);
            context.rotation = panel.artist_gallery_cursor.borrow_mut().select(&shell,
                identity.as_ref().map(|(uri, album_artist)| (uri.as_str(), *album_artist)),
                &track.media_uri, &context);
            context
        });
        if context.is_none() { panel.artist_gallery_cursor.replace(Default::default()); }
        let track_uri = track.map(|track| track.media_uri.clone());
        if *panel.artist_context_track.borrow() != track_uri {
            panel.artist_context_track.replace(track_uri);
            panel.artist_photo_menu.popdown();
        }
        let artist_changed = *panel.artist_identity.borrow() != identity;
        if !artist_changed && *panel.artist_context.borrow() == context {
            return;
        }
        panel.artist_photo_menu.popdown();
        panel.artist_identity.replace(identity.clone());
        panel.artist_context.replace(context.clone());
        let generation = panel.artist_generation.get().wrapping_add(1);
        panel.artist_generation.set(generation);
        if artist_changed || context.is_none() {
            shell.artwork.clear_artwork_tile(&panel.artist_tile);
            self.apply_artist_photo(None);
        }
        let Some(context) = context else { return };
        let catalog = shell.products.library.clone();
        let lookup_identity = identity.clone();
        let task = shell.products.runtime.spawn(async move {
            if let Some((uri, album_artist)) = lookup_identity {
                catalog.artist(&uri, album_artist, false, &library::ReadCancellation::new()).await.ok().flatten()
            } else {
                None
            }
        });
        let weak = Rc::downgrade(self);
        gtk::glib::spawn_future_local(async move {
            let artist = task.await.ok().flatten();
            let Some(player) = weak.upgrade() else { return };
            let Some(shell) = player.shell() else { return };
            let panel = &player.right_panel;
            if panel.artist_generation.get() != generation { return; }
            let (artwork, animate) = crate::library::artist_photo::lyrics_binding(
                &shell, identity.as_ref().map(|(uri, album_artist)| (uri.as_str(), *album_artist)),
                artist.as_ref().and_then(|artist| artist.row.artwork_binding.as_deref()).unwrap_or_default(),
                &context,
            );
            if artwork.stable_identity().is_empty() {
                shell.artwork.clear_artwork_tile(&panel.artist_tile);
                player.apply_artist_photo(None);
                return;
            }
            panel.artist_tile.set_animated(animate);
            // The hidden source shares frames, never changes the actual album cover.
            shell.artwork.bind_artwork_tile(&panel.artist_tile, artwork, 720);
        });
    }

    pub fn save_sidebar_panel_sizes(&self) {
        let Some(shell) = self.shell() else {
            return;
        };
        let panel = &self.right_panel;
        let visible = panel.visible_panels.borrow();
        // A temporary floating presentation must not overwrite the saved split sizes.
        if panel.floating_queue.borrow().is_some() || !panel.root.is_mapped() || visible.len() < 2
            || (shell.settings.current.borrow().right_panel.queue_visible && panel.queue_open.get() == Some(false))
        {
            return;
        }
        let lyrics = visible
            .contains(&SidebarPanel::Lyrics)
            .then(|| panel.modules[SidebarPanel::Lyrics.index()].height())
            .filter(|height| *height > 0);
        let visualizer = visible
            .contains(&SidebarPanel::Visualizer)
            .then(|| panel.modules[SidebarPanel::Visualizer.index()].height())
            .filter(|height| *height > 0);
        let combined = panel.combined.get();
        {
            let settings = shell.settings.current.borrow();
            let saved_lyrics = if combined {
                settings.queue_lyrics_height
            } else {
                settings.right_panel.lyrics_height
            };
            if lyrics.is_none_or(|height| saved_lyrics == Some(height))
                && visualizer
                    .is_none_or(|height| settings.right_panel.visualizer_height == Some(height))
            {
                return;
            }
        }
        shell
            .settings
            .update_app_settings("sidebar panel sizes", |settings| {
                let lyrics_height = if combined {
                    &mut settings.queue_lyrics_height
                } else {
                    &mut settings.right_panel.lyrics_height
                };
                if lyrics.is_some() {
                    *lyrics_height = lyrics;
                }
                if visualizer.is_some() {
                    settings.right_panel.visualizer_height = visualizer;
                }
                true
            });
    }

    /// Keyboard and menu actions follow the same queue as the visible player.
    pub(crate) fn toggle_queue_shortcut(self: &Rc<Self>) {
        if self.fullscreen_player_visible() {
            self.toggle_fullscreen_queue();
        } else {
            self.toggle_library_queue(&self.views.player_controls.library_queue_button);
        }
    }

    /// Only the button changes visibility; the header pin changes destination.
    pub(super) fn toggle_library_queue(self: &Rc<Self>, anchor: &gtk::Button) {
        let Some(shell) = self.shell() else { return };
        if !anchor.is_mapped() || self.fullscreen_player_visible() { return; }
        let pinned = shell.settings.current.borrow().right_panel.queue_visible;
        let open = self.right_panel.queue_open.get().unwrap_or(pinned && self.right_sidebar_visible());
        self.save_sidebar_panel_sizes();
        self.capture_library_queue_scroll();
        self.right_panel.queue_open.set(Some(!open));
        self.sync_library_queue();
    }

    /// Defer topology changes out of GTK allocation/map/unmap emissions.
    pub(crate) fn schedule_library_queue_sync(self: &Rc<Self>) {
        if self.right_panel.queue_sync_pending.replace(true) { return; }
        let weak = Rc::downgrade(self);
        gtk::glib::idle_add_local_once(move || {
            if let Some(player) = weak.upgrade() {
                player.right_panel.queue_sync_pending.set(false);
                player.sync_library_queue();
            }
        });
    }

    fn sync_library_queue(self: &Rc<Self>) {
        let Some(shell) = self.shell() else { return };
        let panel = &self.right_panel;
        let anchor = &self.views.player_controls.library_queue_button;
        let pinned = shell.settings.current.borrow().right_panel.queue_visible;
        let sidebar = self.right_sidebar_visible();
        let available = !self.fullscreen_player_visible() && super::widget_can_render(anchor);
        if panel.queue_open.get().is_none() && available {
            panel.queue_open.set(Some(pinned && sidebar));
        }
        let open = panel.queue_open.get().unwrap_or(pinned);
        let desired = queue_presentation(open, pinned, sidebar);
        let pin_label = tr(if pinned { "Show above playback bar" } else { "Show in right sidebar" });
        panel.queue_pin.set_tooltip_text(Some(&pin_label));
        panel.queue_pin.update_property(&[gtk::accessible::Property::Label(&pin_label)]);
        if pinned { panel.queue_pin.set_state_flags(gtk::StateFlags::CHECKED, false); }
        else { panel.queue_pin.unset_state_flags(gtk::StateFlags::CHECKED); }
        panel.queue_pin.update_state(&[gtk::accessible::State::Pressed(if pinned {
            gtk::AccessibleTristate::True
        } else { gtk::AccessibleTristate::False })]);

        let has_floating = panel.floating_queue.borrow().is_some();
        if has_floating && (desired != QueuePresentation::Floating || !available) {
            // Explicit transfer or topology suspension isn't a user dismissal.
            // Restore in idle, even if a popover never mapped.
            self.close_library_queue_for_sync();
        } else if !has_floating && desired == QueuePresentation::Floating && available {
            self.open_floating_queue(anchor);
        } else {
            self.arrange_sidebar_panels();
        }
        self.update_right_panel_button();
    }

    fn close_library_queue_for_sync(self: &Rc<Self>) {
        let popover = {
            let floating = self.right_panel.floating_queue.borrow();
            let Some(floating) = floating.as_ref() else { return };
            if floating.closing.replace(true) { return; }
            floating.popover.clone()
        };
        self.capture_library_queue_scroll();
        popover.popdown();
        let weak = Rc::downgrade(self);
        gtk::glib::idle_add_local_once(move || {
            if let Some(player) = weak.upgrade() { player.restore_library_queue(&popover); }
        });
    }

    /// Borrow the one existing library queue widget; no queue or DSP commands.
    fn open_floating_queue(self: &Rc<Self>, anchor: &gtk::Button) {
        let Some(shell) = self.shell() else { return };
        let Some(bounds) = anchor.compute_bounds(&shell.chrome.window) else {
            self.right_panel.queue_open.set(Some(false));
            self.arrange_sidebar_panels();
            return;
        };
        let (width, height) = floating_queue_size(shell.chrome.window.width(), bounds.y() as i32);
        self.capture_library_queue_scroll();
        self.save_sidebar_panel_sizes();
        let panel = &self.right_panel;
        let host = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let quad = self.quad_dock_active();
        let popover = gtk::Popover::builder()
            .autohide(!quad)
            .has_arrow(false)
            .position(gtk::PositionType::Top)
            .build();
        popover.add_css_class("freequency-queue-popover");
        if quad {
            popover.set_child(Some(&Self::dock_aux_host(&host)));
        } else {
            host.set_size_request(width, height);
            popover.set_child(Some(&host));
        }
        panel.floating_queue.replace(Some(FloatingQueue {
            popover: popover.clone(),
            host: host.clone(),
            closing: Cell::new(false),
        }));
        // Move the collapse action back to the sidebar before moving its queue.
        self.arrange_sidebar_panels();
        panel.modules[SidebarPanel::Queue.index()].set_child(gtk::Widget::NONE);
        host.append(&panel.queue.root);
        popover.set_parent(anchor);
        let weak = Rc::downgrade(self);
        let restore = move |popover: &gtk::Popover| {
            if popover.has_css_class("freequency-dock-dialog-suspended") { return; }
            let Some(player) = weak.upgrade() else { return };
            let first = {
                let floating = player.right_panel.floating_queue.borrow();
                floating.as_ref().is_some_and(|floating| {
                    floating.popover == *popover && !floating.closing.replace(true)
                })
            };
            if !first { return; }
            player.capture_library_queue_scroll();
            // A user dismissal closes the queue, retaining the preferred
            // destination. An unrenderable anchor merely suspends it.
            let anchor = &player.views.player_controls.library_queue_button;
            if !player.fullscreen_player_visible() && super::widget_can_render(anchor) {
                player.right_panel.queue_open.set(Some(false));
            }
            let weak = Rc::downgrade(&player);
            let popover = popover.clone();
            gtk::glib::idle_add_local_once(move || {
                if let Some(player) = weak.upgrade() { player.restore_library_queue(&popover); }
            });
        };
        popover.connect_closed(restore.clone());
        popover.connect_unmap(restore);
        let weak = Rc::downgrade(self);
        popover.connect_map(move |_| {
            if let Some(player) = weak.upgrade() { player.update_right_panel_button(); }
        });
        if quad { self.register_dock_aux(&popover, false); }
        popover.popup();
        if quad { self.sync_dock_instrument_anchors(); }
        self.update_right_panel_button();
        let weak = Rc::downgrade(self);
        gtk::glib::idle_add_local_once(move || {
            if let Some(player) = weak.upgrade() {
                if !popover.is_mapped() && !popover.has_css_class("freequency-dock-dialog-suspended")
                    && player.right_panel.floating_queue.borrow().as_ref().is_some_and(|f| f.popover == popover && !f.closing.get())
                {
                    // Failed to map in a usable layout: don't retry endlessly.
                    if super::widget_can_render(&player.views.player_controls.library_queue_button) {
                        player.right_panel.queue_open.set(Some(false));
                    }
                    player.restore_library_queue(&popover);
                }
            }
        });
    }

    fn restore_library_queue(self: &Rc<Self>, popover: &gtk::Popover) {
        let panel = &self.right_panel;
        // Ignore delayed signals belonging to an earlier presentation.
        if !panel.floating_queue.borrow().as_ref()
            .is_some_and(|floating| floating.popover == *popover)
        { return; }
        let Some(floating) = panel.floating_queue.take() else { return };
        floating.host.remove(&panel.queue.root);
        panel.modules[SidebarPanel::Queue.index()].set_child(Some(&panel.queue.root));
        if popover.parent().is_some() { popover.unparent(); }
        self.arrange_sidebar_panels();
        self.update_right_panel_button();
        self.schedule_library_queue_sync();
    }

    /// Fullscreen and library queue buttons reflect their own presentations.
    pub fn update_right_panel_button(&self) {
        let controls = &self.views.player_controls;
        let library_button = &controls.library_queue_button;
        let floating = self.right_panel.floating_queue.borrow().as_ref()
            .is_some_and(|floating| !floating.closing.get() && floating.popover.is_mapped());
        let sidebar = self.right_sidebar_visible()
            && self.right_panel.visible_panels.borrow().contains(&SidebarPanel::Queue)
            && self.right_panel.floating_queue.borrow().is_none();
        let open = floating || sidebar;
        if open {
            library_button.set_state_flags(gtk::StateFlags::CHECKED, false);
        } else {
            library_button.unset_state_flags(gtk::StateFlags::CHECKED);
        }
        library_button.update_state(&[gtk::accessible::State::Pressed(if open {
            gtk::AccessibleTristate::True
        } else {
            gtk::AccessibleTristate::False
        })]);
        let button = &controls.queue_button;
        if controls.view_seat_shown() {
            let open = self.views.fullscreen_player.queue_shown();
            if open {
                button.set_state_flags(gtk::StateFlags::CHECKED, false);
            } else {
                button.unset_state_flags(gtk::StateFlags::CHECKED);
            }
            button.update_state(&[gtk::accessible::State::Pressed(if open {
                gtk::AccessibleTristate::True
            } else {
                gtk::AccessibleTristate::False
            })]);
        } else {
            button.unset_state_flags(gtk::StateFlags::CHECKED);
            button.reset_state(gtk::AccessibleState::Pressed);
        }
    }

    pub fn set_right_panel_combined(self: &Rc<Self>, combined: bool) {
        let Some(shell) = self.shell() else {
            return;
        };
        self.save_sidebar_panel_sizes();
        shell
            .settings
            .set_app_setting("combine sidebar panels", combined, |settings| {
                &mut settings.right_panel.combined
            });
        self.arrange_sidebar_panels();
        self.sync_visualizer_state();
    }

    pub fn set_sidebar_queue_visible(self: &Rc<Self>, visible: bool) {
        let Some(shell) = self.shell() else { return };
        self.save_sidebar_panel_sizes();
        self.capture_library_queue_scroll();
        let previous = shell.settings.current.borrow().right_panel.queue_visible;
        let open = self.right_panel.queue_open.get().unwrap_or(previous && self.right_sidebar_visible());
        // Pinning explicitly opens the sidebar; unpinning keeps an open queue
        // visible above the playback bar but never opens a closed queue.
        self.right_panel.queue_open.set(Some(open || visible));
        shell.settings.set_app_setting("sidebar queue destination", visible, |settings| {
            &mut settings.right_panel.queue_visible
        });
        if visible && !self.right_sidebar_visible() { shell.set_right_sidebar_visible(true); }
        self.sync_library_queue();
    }

    fn move_sidebar_panel(self: &Rc<Self>, panel: SidebarPanel, direction: isize) {
        let Some(shell) = self.shell() else {
            return;
        };
        let Some((_, controls)) = self
            .right_panel
            .controls
            .iter()
            .find(|(candidate, _)| *candidate == panel)
        else {
            return;
        };
        let had_focus = controls.up.has_focus() || controls.down.has_focus();
        self.save_sidebar_panel_sizes();
        let visible = self.right_panel.visible_panels.borrow().clone();
        let Some(index) = visible.iter().position(|candidate| *candidate == panel) else { return };
        let Some(neighbor) = index.checked_add_signed(direction).and_then(|i| visible.get(i)) else { return };
        let changed = shell.settings.update_app_settings("sidebar panel order", |settings| {
            // Reorder the visible pair without treating a temporarily hidden
            // pinned queue as a neighbor or modifying the preferred destination.
            let order = &mut settings.right_panel.order;
            let (Some(from), Some(to)) = (
                order.iter().position(|candidate| *candidate == panel),
                order.iter().position(|candidate| candidate == neighbor),
            ) else { return false };
            order.swap(from, to);
            true
        }).is_some();
        if !changed {
            return;
        }
        self.arrange_sidebar_panels();
        if !had_focus {
            return;
        }
        let (requested, other) = if direction < 0 {
            (&controls.up, &controls.down)
        } else {
            (&controls.down, &controls.up)
        };
        if requested.is_sensitive() {
            requested.grab_focus();
        } else {
            other.grab_focus();
        }
    }

    pub(super) fn arrange_sidebar_panels(&self) {
        let Some(shell) = self.shell() else {
            return;
        };
        let (mut settings, combined_height) = {
            let settings = shell.settings.current.borrow();
            (settings.right_panel.clone(), settings.queue_lyrics_height)
        };
        settings.queue_visible = sidebar_queue_visible(
            settings.queue_visible,
            self.right_panel.floating_queue.borrow().is_some(),
            self.right_panel.queue_open.get().unwrap_or(settings.queue_visible),
        );
        self.right_panel.rebuild(
            &settings,
            combined_height,
            self.lyrics.panel_visible.get(),
            &self.views.visualizer.sidebar_area,
        );
    }

    pub fn set_right_panel_media_visibility(
        self: &Rc<Self>,
        lyrics_visible: bool,
        visualizer_visible: bool,
    ) {
        let Some(shell) = self.shell() else {
            return;
        };
        if self.lyrics.panel_visible.get() != lyrics_visible
            || self.right_panel.visualizer_visible.get() != visualizer_visible
        {
            self.save_sidebar_panel_sizes();
        }
        self.lyrics.panel_visible.set(lyrics_visible);
        self.right_panel.visualizer_visible.set(visualizer_visible);
        shell
            .settings
            .update_app_settings("right panel media visibility", |settings| {
                if settings.lyrics_panel_visible == lyrics_visible
                    && settings.visualizer_panel_visible == visualizer_visible
                {
                    return false;
                }
                settings.lyrics_panel_visible = lyrics_visible;
                settings.visualizer_panel_visible = visualizer_visible;
                true
            });
        apply_sidebar_media_visibility(Rc::clone(self));
    }
}

fn connect_artist_photo_menu(player: &Rc<crate::player::PlayerUi>) {
    let panel = &player.right_panel;
    panel.artist_tile.set_animation_mirrors(&[
        &panel.artist_preview, &panel.artist_background,
        &player.views.fullscreen_player.artist_lyrics_background,
    ]);
    let weak = Rc::downgrade(player);
    panel.artist_tile.connect_texture(Rc::new(move |texture| {
        if let Some(player) = weak.upgrade() {
            player.apply_artist_photo(Some(texture.upcast_ref()));
        }
    }));
    let menu = &panel.artist_photo_menu;
    let popover = gtk::Popover::new();
    popover.set_position(gtk::PositionType::Top);
    popover.add_css_class("freequency-artist-media-dock");
    let weak = Rc::downgrade(player);
    popover.connect_show(move |popover| {
        popover.set_child(None::<&gtk::Widget>);
        let Some(player) = weak.upgrade() else { return };
        let Some(shell) = player.shell() else { return };
        let Some((uri, album_artist)) = player.right_panel.artist_identity.borrow().clone() else {
            popover.set_child(Some(&gtk::Label::new(Some(&tr("Artist is not identified in the library.")))));
            return;
        };
        let content = crate::library::artist_photo::media_dock_content(
            &shell, popover, &uri, album_artist, &player.right_panel.artist_name.text(),
        );
        if let Some(track) = player.selected_playback().as_deref()
            .and_then(|state| state.transport.current.as_ref()).map(|current| current.row.track.clone())
        {
            crate::library::artist_photo::append_context_action(
                &shell, popover, &content, &uri, album_artist, &track);
        }
        popover.set_child(Some(&content));
    });
    menu.set_popover(Some(&popover));

}

pub fn connect_sidebar_controls(shell: &Rc<crate::player::PlayerUi>) {
    connect_artist_photo_menu(shell);
    super::playback_settings::configure_right_sidebar_settings(&shell.right_panel.sidebar_settings, shell);
    let weak = Rc::downgrade(shell);
    shell.right_panel.queue_pin.connect_clicked(move |_| {
        let Some(player) = weak.upgrade() else { return };
        let Some(shell) = player.shell() else { return };
        let pinned = shell.settings.current.borrow().right_panel.queue_visible;
        player.set_sidebar_queue_visible(!pinned);
    });
    let anchor = &shell.views.player_controls.library_queue_button;
    let weak = Rc::downgrade(shell);
    anchor.connect_map(move |_| {
        if let Some(player) = weak.upgrade() { player.schedule_library_queue_sync(); }
    });
    let weak = Rc::downgrade(shell);
    anchor.connect_unmap(move |_| {
        if let Some(player) = weak.upgrade() { player.schedule_library_queue_sync(); }
    });
    shell.schedule_library_queue_sync();
    let events = gtk::EventControllerLegacy::new();
    events.set_propagation_phase(gtk::PropagationPhase::Capture);
    let weak = Rc::downgrade(shell);
    events.connect_event(move |_, event| {
        // Observe completion without competing with GTK's divider gestures.
        if matches!(
            event.event_type(),
            gtk::gdk::EventType::ButtonRelease
                | gtk::gdk::EventType::TouchEnd
                | gtk::gdk::EventType::KeyRelease
        ) && let Some(shell) = weak.upgrade()
        {
            shell.save_sidebar_panel_sizes();
        }
        gtk::glib::Propagation::Proceed
    });
    shell.right_panel.root.add_controller(events);
    for (panel, controls) in &shell.right_panel.controls {
        let panel = *panel;
        for (button, direction) in [(&controls.up, -1), (&controls.down, 1)] {
            let weak = Rc::downgrade(shell);
            button.connect_clicked(move |_| {
                if let Some(shell) = weak.upgrade() {
                    shell.move_sidebar_panel(panel, direction);
                }
            });
        }
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak = Rc::downgrade(shell);
        keys.connect_key_pressed(move |_, key, _, modifiers| {
            if !modifiers.is_empty() {
                return gtk::glib::Propagation::Proceed;
            }
            let direction = match key {
                gtk::gdk::Key::Up | gtk::gdk::Key::KP_Up => -1,
                gtk::gdk::Key::Down | gtk::gdk::Key::KP_Down => 1,
                _ => return gtk::glib::Propagation::Proceed,
            };
            if let Some(shell) = weak.upgrade() {
                shell.move_sidebar_panel(panel, direction);
            }
            gtk::glib::Propagation::Stop
        });
        controls.root.add_controller(keys);
    }
}

pub fn apply_sidebar_media_visibility(shell: Rc<crate::player::PlayerUi>) {
    shell.arrange_sidebar_panels();
    shell.refresh_freequency_artist_photo();
    shell
        .views
        .visualizer
        .sidebar_area
        .set_visible(shell.right_panel.visualizer_visible.get());
    if shell.lyrics.panel_visible.get() {
        shell.sync_visible_lyrics_surfaces();
    } else {
        shell.update_lyrics_highlight();
    }
    shell.sync_visualizer_state();
}

impl Shell {
    pub(crate) fn toggle_right_panel(self: &Rc<Self>) {
        if self.right_sidebar_mode().is_visible() {
            self.set_right_sidebar_mode(RightSidebarMode::Hidden);
        } else {
            self.restore_right_sidebar_mode();
        }
    }

    pub(crate) fn restore_right_sidebar_mode(self: &Rc<Self>) {
        let width = self.layout_width();
        let mut requested = self.settings.current.borrow().layout.clone();
        let profile = match resolve_layout(&requested, width).profile {
            ActiveLayoutProfile::Default => &mut requested.default_profile,
            ActiveLayoutProfile::Narrow => &mut requested.narrow_profile,
        };
        let mode = profile.right_recovery_mode();
        profile.set_right_sidebar_mode(mode);
        let fits = resolve_layout(&requested, width).right_sidebar.is_visible();
        self.set_right_sidebar_mode(mode);
        if !fits {
            self.control_feedback.show_feedback_toast(tr(
                "Make the window wider to show the right sidebar",
            ));
        }
    }

    pub(crate) fn set_right_sidebar_visible(self: &Rc<Self>, visible: bool) {
        self.set_right_sidebar_mode(if visible {
            RightSidebarMode::Visible
        } else {
            RightSidebarMode::Hidden
        });
    }

    pub(crate) fn set_right_sidebar_mode(self: &Rc<Self>, mode: RightSidebarMode) {
        if mode != RightSidebarMode::Visible {
            self.player_ui.save_sidebar_panel_sizes();
        }
        let active_profile =
            resolve_layout(&self.settings.current.borrow().layout, self.layout_width()).profile;
        self.settings
            .update_app_settings("right sidebar setting", |settings| {
                let profile = match active_profile {
                    ActiveLayoutProfile::Default => &mut settings.layout.default_profile,
                    ActiveLayoutProfile::Narrow => &mut settings.layout.narrow_profile,
                };
                profile.set_right_sidebar_mode(mode)
            });
        self.update_layout();
        self.chrome.window.queue_resize();
    }

    pub(crate) fn toggle_lyrics_panel(self: &Rc<Self>) {
        let visible = !self.right_sidebar_visible() || !self.player_ui.lyrics.panel_visible.get();
        self.set_lyrics_panel_visible(visible);
    }

    pub(crate) fn set_lyrics_panel_visible(self: &Rc<Self>, visible: bool) {
        self.set_right_panel_media_visibility(
            visible,
            self.player_ui.right_panel.visualizer_visible.get(),
        );
    }

    pub(crate) fn set_visualizer_panel_visible(self: &Rc<Self>, visible: bool) {
        self.set_right_panel_media_visibility(self.player_ui.lyrics.panel_visible.get(), visible);
    }

    pub(crate) fn set_right_panel_media_visibility(
        self: &Rc<Self>,
        lyrics_visible: bool,
        visualizer_visible: bool,
    ) {
        if (lyrics_visible || visualizer_visible) && !self.right_sidebar_visible() {
            self.set_right_sidebar_visible(true);
        }
        self.player_ui
            .set_right_panel_media_visibility(lyrics_visible, visualizer_visible);
    }
}


#[cfg(test)]
mod header_tests {
    use super::*;

    #[test]
    fn freequency_artist_media_lyrics_modes_never_duplicate_the_portrait() {
        use super::artist_lyrics_visibility as visible;
        assert_eq!(visible(true, true, false, true, true), (true, false));
        assert_eq!(visible(true, true, false, false, true), (false, true));
        assert_eq!(visible(true, true, false, false, false), (false, false));
        assert_eq!(visible(true, true, false, true, false), (true, false));
        assert_eq!(visible(true, true, true, true, true), (false, false));
        assert_eq!(visible(false, true, false, false, true), (false, false));
        assert_eq!(visible(true, false, false, true, true), (false, false));
    }

    #[test]
    fn freequency_panel_edge_floating_queue_does_not_change_pinning() {
        use QueuePresentation::{Closed, Floating, Sidebar};
        for pinned in [false, true] {
            for available in [false, true] {
                assert_eq!(queue_presentation(false, pinned, available), Closed);
                let open = if pinned && available { Sidebar } else { Floating };
                assert_eq!(queue_presentation(true, pinned, available), open);
            }
            assert_eq!(sidebar_queue_visible(pinned, false, true), pinned);
            assert!(!sidebar_queue_visible(pinned, true, true));
            assert!(!sidebar_queue_visible(pinned, false, false));
        }
        assert_eq!(queue_presentation(true, true, false), Floating);
        assert_eq!(queue_presentation(true, true, true), Sidebar);
        assert_eq!(floating_queue_size(1920, 900), (400, 480));
        assert_eq!(floating_queue_size(320, 240), (296, 216));
        assert_eq!(floating_queue_size(0, 0), (1, 1));
    }

    #[test]
    fn freequency_panel_edge_integrated_host_follows_visible_module_order() {
        use SidebarPanel::{Lyrics, Queue, Visualizer};
        let mut settings = RightPanelSettings::default();

        assert_eq!(
            collapse_header_panel(&settings.visible_panels(true, false)),
            Some(Lyrics)
        );
        assert_eq!(
            collapse_header_panel(&settings.visible_panels(false, false)),
            Some(Queue)
        );
        settings.order = vec![Visualizer, Queue, Lyrics];
        assert_eq!(
            collapse_header_panel(&settings.visible_panels(true, true)),
            Some(Visualizer)
        );
        settings.queue_visible = false;
        settings.combined = true;
        assert_eq!(
            collapse_header_panel(&settings.visible_panels(false, true)),
            Some(Lyrics)
        );
        assert_eq!(
            collapse_header_panel(&settings.visible_panels(false, false)),
            None
        );
    }
}
