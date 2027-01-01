use crate::widgets::{
    artwork::ArtworkTile,
    selection::{PlayTarget, PlaylistEntrySelectionSnapshot, TrackSelectionSnapshot},
};
use adw::prelude::*;
use gtk::glib;
use rufin_core::artwork::ArtworkBinding;
use rufin_core::playback::PlayRequest;
use std::ops::Range;
use std::{cell::RefCell, rc::Rc};

#[derive(Clone)]
pub enum CollectionTargets {
    Ready(Vec<PlayTarget>),
    Parents(Vec<(library::ListRead, Vec<Range<usize>>)>),
}

impl CollectionTargets {
    pub fn count(&self) -> usize {
        match self {
            Self::Ready(targets) => targets.len(),
            Self::Parents(reads) => reads
                .iter()
                .flat_map(|(_, ranges)| ranges)
                .map(|range| range.len())
                .sum(),
        }
    }
    /// The playlists and smart playlists it names.
    pub async fn collections(
        &self,
        catalog: &library::Catalog,
    ) -> Result<Vec<library::Collection>, String> {
        use rufin_core::route::Route;
        match self {
            Self::Ready(targets) => targets
                .iter()
                .map(|target| match target {
                    PlayTarget::Route(Route::PlaylistDetail(key)) => {
                        Ok(library::Collection::Playlist(*key))
                    }
                    PlayTarget::Route(Route::SmartPlaylistDetail(key)) => {
                        Ok(library::Collection::Smart { key: *key, now: 0 })
                    }
                    _ => Err("Selection does not contain playlists".into()),
                })
                .collect(),
            Self::Parents(reads) => {
                let mut collections = Vec::new();
                for (read, ranges) in reads {
                    collections.extend(selected_parent_collections(catalog, read, ranges).await?);
                }
                Ok(collections)
            }
        }
    }
}

async fn selected_parent_collections(
    catalog: &library::Catalog,
    read: &library::ListRead,
    ranges: &[Range<usize>],
) -> Result<Vec<library::Collection>, String> {
    let cancel = library::ReadCancellation::new();
    catalog
        .selected_collections(read, ranges, &cancel)
        .await
        .map_err(|error| error.to_string())
}

/// Lets a drag of a selected collection row carry the selected rows of `rows`' list.
pub fn install_parent_selection(rows: &crate::widgets::view_model::Rows<library::Row>) {
    let weak = rows.list_model().downgrade();
    rows.list_model()
        .set_collection_selection(Box::new(move |dragged, positions| {
            let rows = crate::widgets::view_model::Rows::<library::Row>::of(&weak.upgrade()?);
            let read = rows.view()?.list()?.clone();
            let same = |row: &library::Row| PlayTarget::of_row(row).as_ref() == Some(dragged);
            let position = rows.ready_position(same)?;
            positions.contains(position).then(|| {
                CollectionTargets::Parents(vec![(
                    read,
                    crate::widgets::selection::selected_ranges(positions),
                )])
            })
        }));
}
const PLAYLIST_DRAG_ICON_WIDTH: i32 = 180;
const PLAYLIST_DRAG_ICON_COVER_SIZE: i32 = 36;

fn drop_item(widget: &gtk::Widget) -> (gtk::Widget, bool) {
    let mut item = widget.clone();
    while let Some(parent) = item.parent() {
        if parent.is::<gtk::GridView>() {
            return (item, true);
        }
        if item.css_name() == "row" {
            return (item, false);
        }
        item = parent;
    }
    (widget.clone(), false)
}

/// The classes that draw drop feedback on a row or card.
const DROP_FEEDBACK: &[&str] = &[
    "drop-feedback",
    "media-drop-row",
    "order-drop-before",
    "order-drop-after",
    "order-drop-left",
    "order-drop-right",
];

/// Draws the line a list row shows where an order drop at `x`, `y` on `widget` lands, and
/// answers the row that draws it.
pub fn show_order_line(widget: &gtk::Widget, x: f64, y: f64) -> gtk::Widget {
    let (row, _) = drop_item(widget);
    clear_drop_feedback(&row);
    row.add_css_class("drop-feedback");
    row.add_css_class(if order_drop_after(widget, x, y) {
        "order-drop-after"
    } else {
        "order-drop-before"
    });
    row
}

pub fn clear_widget_drop_feedback(widget: &gtk::Widget) {
    clear_drop_feedback(&drop_item(widget).0);
}

pub fn clear_drop_feedback(row: &gtk::Widget) {
    for class in DROP_FEEDBACK {
        row.remove_css_class(class);
    }
}

pub fn order_drop_after(widget: &gtk::Widget, x: f64, y: f64) -> bool {
    if drop_item(widget).1 {
        let right = x >= f64::from(widget.width()) / 2.0;
        right != (widget.direction() == gtk::TextDirection::Rtl)
    } else {
        y >= f64::from(widget.height()) / 2.0
    }
}

pub fn style_order_drop_target(
    drop: &gtk::DropTarget,
    split: bool,
    is_order: impl Fn(&gtk::DropTarget) -> bool + 'static,
) {
    let current = Rc::new(RefCell::new(None::<gtk::glib::WeakRef<gtk::Widget>>));
    let motion_current = Rc::clone(&current);
    let position = Rc::new(std::cell::Cell::new((0.0, 0.0)));
    let motion_position = Rc::clone(&position);
    let motion = Rc::new(move |drop: &gtk::DropTarget, x: f64, y: f64| {
        motion_position.set((x, y));
        if let Some(previous) = motion_current
            .borrow_mut()
            .take()
            .and_then(|weak| weak.upgrade())
        {
            clear_drop_feedback(&previous);
        }
        let Some(widget) = drop.widget() else {
            return gtk::gdk::DragAction::empty();
        };
        let (row, grid) = drop_item(&widget);
        let order = is_order(drop);
        let after = split && order_drop_after(&widget, x, y);
        row.add_css_class("drop-feedback");
        row.add_css_class(if !order {
            "media-drop-row"
        } else if grid {
            if after != (widget.direction() == gtk::TextDirection::Rtl) {
                "order-drop-right"
            } else {
                "order-drop-left"
            }
        } else if after {
            "order-drop-after"
        } else {
            "order-drop-before"
        });
        motion_current.replace(Some(row.downgrade()));
        let actions = drop
            .current_drop()
            .map_or(drop.actions(), |current| current.actions() & drop.actions());
        if order && actions.contains(gtk::gdk::DragAction::MOVE) {
            gtk::gdk::DragAction::MOVE
        } else {
            gtk::gdk::DragAction::COPY
        }
    });
    let enter = Rc::clone(&motion);
    drop.connect_enter(move |drop, x, y| enter(drop, x, y));
    let changed = Rc::clone(&motion);
    let active = Rc::clone(&current);
    drop.set_preload(true);
    drop.connect_notify_local(Some("value"), move |drop, _| {
        let entered = active.borrow().is_some();
        if entered {
            let (x, y) = position.get();
            changed(drop, x, y);
        }
    });
    drop.connect_motion(move |drop, x, y| motion(drop, x, y));
    let clear = Rc::new(move || {
        if let Some(row) = current.borrow_mut().take().and_then(|weak| weak.upgrade()) {
            clear_drop_feedback(&row);
        }
    });
    drop.connect_leave({
        let clear = Rc::clone(&clear);
        move |_| clear()
    });
    // The controller can be detached or its row recycled before GTK emits leave.
    // Observe its widget once attached, without retaining the widget.
    drop.connect_notify_local(Some("widget"), move |drop, _| {
        if let Some(widget) = drop.widget() {
            let clear = Rc::clone(&clear);
            widget.connect_unmap(move |_| clear());
        } else {
            clear();
        }
    });
}

#[derive(Clone, Default)]
pub struct MediaDragPreviewBinding {
    prepared: Rc<RefCell<Option<PlaylistDragPreview>>>,
    active_tile: Rc<RefCell<Option<ArtworkTile>>>,
    active_icon: Rc<RefCell<Option<glib::WeakRef<gtk::DragIcon>>>>,
}

// GTK normally destroys its drag icon with the drag, but a custom native drag
// surface can remain visible on Windows. Track only a weak reference, and never
// ask for a new DragIcon while handling a completed drag. There can be at most
// one visible media preview on this UI thread, even across recycled grid cells.
thread_local! {
    static LAST_MEDIA_DRAG_ICON: RefCell<Option<glib::WeakRef<gtk::DragIcon>>> =
        const { RefCell::new(None) };
}

fn dismiss_drag_icon(icon: &gtk::DragIcon) {
    icon.set_visible(false);
    icon.set_child(None::<&gtk::Widget>);
}

fn dismiss_last_media_drag_icon() {
    let previous = LAST_MEDIA_DRAG_ICON.with(|last| last.borrow_mut().take());
    if let Some(icon) = previous.and_then(|weak| weak.upgrade()) {
        dismiss_drag_icon(&icon);
    }
}

#[derive(Clone)]
struct PlaylistDragPreview {
    title: String,
    artwork: PlaylistDragPreviewArtwork,
}

#[derive(Clone)]
enum PlaylistDragPreviewArtwork {
    Resident(Option<gtk::gdk::Paintable>),
    CacheOnly {
        artwork: std::rc::Weak<crate::widgets::artwork::ArtworkState>,
        binding: ArtworkBinding,
    },
}

const NATIVE_DRAG_SIZE: i32 = 64;

/// Paint one immutable frame at thumbnail size. A generic media icon is used
/// for an uncached cover, so dragging does not start a decode or network job.
fn frozen_native_drag_preview(
    widget: &gtk::Widget,
    artwork: Option<&gtk::gdk::Paintable>,
) -> gtk::gdk::Paintable {
    let theme = gtk::IconTheme::for_display(&widget.display());
    let fallback = theme.lookup_icon(
        "rufin-audio-x-generic-symbolic",
        &[],
        NATIVE_DRAG_SIZE,
        widget.scale_factor(),
        widget.direction(),
        gtk::IconLookupFlags::FORCE_SYMBOLIC,
    );
    let Some(renderer) = widget.native().and_then(|native| native.renderer()) else {
        return fallback.upcast();
    };
    let size = f64::from(NATIVE_DRAG_SIZE);
    let bounds = gtk::graphene::Rect::new(0.0, 0.0, size as f32, size as f32);
    let snapshot = gtk::Snapshot::new();
    snapshot.push_clip(&bounds);
    snapshot.append_color(&gtk::gdk::RGBA::new(0.18, 0.18, 0.18, 1.0), &bounds);
    if let Some(artwork) = artwork {
        let (width, height) = native_drag_cover_size(artwork.intrinsic_aspect_ratio());
        snapshot.translate(&gtk::graphene::Point::new(
            ((size - width) / 2.0) as f32,
            ((size - height) / 2.0) as f32,
        ));
        artwork.snapshot(&snapshot, width, height);
    } else {
        snapshot.translate(&gtk::graphene::Point::new(16.0, 16.0));
        fallback.snapshot_symbolic(
            &snapshot, 32.0, 32.0,
            &[gtk::gdk::RGBA::new(1.0, 1.0, 1.0, 1.0)],
        );
    }
    snapshot.pop();
    match snapshot.to_node() {
        Some(node) => renderer.render_texture(node, Some(&bounds)).upcast(),
        None => fallback.upcast(),
    }
}

fn native_drag_cover_size(aspect_ratio: f64) -> (f64, f64) {
    let size = f64::from(NATIVE_DRAG_SIZE);
    // Cover-fit without division by zero or unusually large render targets.
    let ratio = if aspect_ratio.is_finite() && aspect_ratio > 0.0 {
        aspect_ratio.clamp(0.25, 4.0)
    } else {
        1.0
    };
    (size * ratio.max(1.0), size / ratio.min(1.0))
}

/// Windows can leave the native icon surface alive even after the controller
/// forgets its paintable. Keep weak identities for the drag and the icon GTK
/// has already created, not the source cell or a new icon at completion.
struct NativeDragPreview {
    drag: glib::WeakRef<gtk::gdk::Drag>,
    source: glib::WeakRef<gtk::DragSource>,
    owner: Option<glib::WeakRef<gtk::Window>>,
    icon: glib::WeakRef<gtk::DragIcon>,
    drop_performed: bool,
}

thread_local! {
    static NATIVE_MEDIA_DRAG: RefCell<Option<NativeDragPreview>> =
        const { RefCell::new(None) };
}

fn hide_native_preview(preview: &NativeDragPreview) {
    if let Some(icon) = preview.icon.upgrade() {
        dismiss_drag_icon(&icon);
    }
}

fn finish_native_drag(drag: &gtk::gdk::Drag) {
    let preview = NATIVE_MEDIA_DRAG.with(|active| {
        let mut active = active.borrow_mut();
        if active
            .as_ref()
            .is_some_and(|preview| preview.drag.upgrade().as_ref() == Some(drag))
        {
            active.take()
        } else {
            None
        }
    });
    if let Some(preview) = preview {
        hide_native_preview(&preview);
    }
}

fn native_drop_performed(drag: &gtk::gdk::Drag) {
    let icon = NATIVE_MEDIA_DRAG.with(|active| {
        let mut active = active.borrow_mut();
        let preview = active.as_mut()?;
        if preview.drag.upgrade().as_ref() != Some(drag) {
            return None;
        }
        preview.drop_performed = true;
        preview.icon.upgrade()
    });
    if let Some(icon) = icon {
        dismiss_drag_icon(&icon);
    }
}

fn track_native_drag(source: &gtk::DragSource, drag: &gtk::gdk::Drag) {
    // set_icon already uses this native GTK drag icon. Never create a live
    // ArtworkTile here or request an icon after the GDK drag has finished.
    let icon = gtk::DragIcon::for_drag(drag);
    let owner = source
        .widget()
        .and_then(|widget| widget.root())
        .and_downcast::<gtk::Window>()
        .map(|window| window.downgrade());
    let preview = NativeDragPreview {
        drag: drag.downgrade(),
        source: source.downgrade(),
        owner,
        icon: icon.downgrade(),
        drop_performed: false,
    };
    if let Some(previous) = NATIVE_MEDIA_DRAG.with(|active| active.replace(Some(preview))) {
        hide_native_preview(&previous);
    }
    // A successful drop only dismisses the preview. It must never cancel
    // GDK's accepted action or repeat the queue insertion.
    drag.connect_drop_performed(native_drop_performed);
    drag.connect_dnd_finished(finish_native_drag);
    drag.connect_cancel(|drag, _| finish_native_drag(drag));
}

/// A taskbar minimize need not unmap a GTK widget. Explicitly cancel an active
/// drag belonging to this window before it can leave a floating native surface.
/// Removing the registry entry first makes cancel/end/unmap reentrancy safe.
pub(crate) fn cancel_native_media_drag_for_window(window: &impl IsA<gtk::Window>) {
    let preview = NATIVE_MEDIA_DRAG.with(|active| {
        let mut active = active.borrow_mut();
        if active.as_ref().is_some_and(|preview| {
            preview
                .owner
                .as_ref()
                .and_then(|owner| owner.upgrade())
                .as_ref()
                == Some(window.as_ref())
        }) {
            active.take()
        } else {
            None
        }
    });
    let Some(preview) = preview else { return };
    hide_native_preview(&preview);
    if let (Some(source), Some(drag)) = (preview.source.upgrade(), preview.drag.upgrade())
        && native_drag_should_cancel(preview.drop_performed, source.drag().as_ref() == Some(&drag))
    {
        source.drag_cancel();
    }
}

fn native_drag_should_cancel(drop_performed: bool, same_drag: bool) -> bool {
    !drop_performed && same_drag
}

fn release_native_drag_preview(source: &gtk::DragSource) {
    let weak = source.downgrade();
    // The source owns the icon until GDK finishes the drag. Reset on the next
    // main-loop turn, never while an active drag is still using its icon.
    glib::idle_add_local_once(move || {
        if let Some(source) = weak.upgrade()
            && source.drag().is_none()
        {
            source.set_icon(None::<&gtk::gdk::Paintable>, 0, 0);
        }
    });
}

#[cfg(test)]
mod native_drag_tests {
    use super::*;

    #[test]
    fn freequency_media_drag_lifecycle_never_cancels_a_drop_or_a_new_gesture() {
        assert!(native_drag_should_cancel(false, true));
        assert!(!native_drag_should_cancel(true, true));
        assert!(!native_drag_should_cancel(false, false));
        assert!(!native_drag_should_cancel(true, false));
    }

    #[test]
    fn freequency_media_drag_policy_keeps_tracks_and_playlists_not_albums_or_artists() {
        use rufin_core::route::Route;
        let blocked = [
            Route::AlbumDetail("album".into()),
            Route::ArtistDetail("artist".into()),
            Route::AlbumArtistDetail("artist".into()),
            Route::ArtistDiscography("artist".into()),
            Route::AlbumArtistDiscography("artist".into()),
        ];
        for route in blocked {
            let target = PlayTarget::Route(route);
            assert!(!media_target_can_drag(&target));
            assert!(!media_source_can_drag(&MediaDragSource::capture_target(target)));
        }
        let track = PlayTarget::Track(library::TrackKey::from_raw(1));
        let playlist = PlayTarget::Route(Route::PlaylistDetail(library::PlaylistKey::from_raw(1)));
        assert!(media_target_can_drag(&track));
        assert!(media_target_can_drag(&playlist));
        assert!(media_source_can_drag(&MediaDragSource::media_uris(["track".to_string()])));
        let mixed = MediaDragSource::Targets {
            targets: CollectionTargets::Ready(vec![
                playlist,
                PlayTarget::Route(Route::AlbumDetail("album".into())),
            ]),
        };
        assert!(!media_source_can_drag(&mixed));
        for (kind, allowed) in [
            (library::ListKind::Albums, false),
            (library::ListKind::Artists { album_artist: true }, false),
            (library::ListKind::Playlists { now: 0 }, true),
        ] {
            let read = library::ListRead::new(kind, None, library::LibraryField::Title);
            let source = MediaDragSource::Targets {
                targets: CollectionTargets::Parents(vec![(read, vec![0..2])]),
            };
            assert_eq!(media_source_can_drag(&source), allowed);
        }
    }

    #[test]
    fn native_drag_cover_is_bounded_for_all_aspect_ratios() {
        assert_eq!(native_drag_cover_size(1.0), (64.0, 64.0));
        assert_eq!(native_drag_cover_size(2.0), (128.0, 64.0));
        assert_eq!(native_drag_cover_size(0.5), (64.0, 128.0));
        for ratio in [0.0, f64::NAN, f64::INFINITY, 0.0001, 10000.0] {
            let (width, height) = native_drag_cover_size(ratio);
            assert!(width.is_finite() && height.is_finite());
            assert!((64.0..=256.0).contains(&width));
            assert!((64.0..=256.0).contains(&height));
        }
    }
}

impl MediaDragPreviewBinding {
    pub fn connect(&self, source: &gtk::DragSource) {
        // On Windows use a frozen, bounded native drag paintable instead of
        // parenting our own live widget into GtkDragIcon. GTK owns the native
        // icon lifetime; the existing payload and targets remain unchanged.
        if cfg!(target_os = "windows") {
            let prepared = Rc::clone(&self.prepared);
            source.connect_drag_begin(move |source, drag| {
                let Some(widget) = source.widget() else { return };
                let artwork = prepared.borrow().as_ref().and_then(|preview| {
                    match &preview.artwork {
                        PlaylistDragPreviewArtwork::Resident(artwork) => {
                            artwork.as_ref().map(|paintable| paintable.current_image())
                        }
                        PlaylistDragPreviewArtwork::CacheOnly { artwork, binding } => {
                            artwork.upgrade()
                                .and_then(|artwork| artwork.drag_preview_texture(binding))
                                .map(|texture| texture.upcast())
                        }
                    }
                });
                let icon = frozen_native_drag_preview(&widget, artwork.as_ref());
                source.set_icon(Some(&icon), NATIVE_DRAG_SIZE / 2, NATIVE_DRAG_SIZE / 2);
                track_native_drag(source, drag);
            });
            let finished = self.clone();
            source.connect_drag_end(move |source, drag, _| {
                finish_native_drag(drag);
                finished.clear();
                release_native_drag_preview(source);
            });
            let cancelled = self.clone();
            source.connect_drag_cancel(move |source, drag, _| {
                finish_native_drag(drag);
                cancelled.clear();
                release_native_drag_preview(source);
                // Suppress GTK's failed-drag return animation: the icon is already hidden.
                true
            });
            return;
        }

        let prepared = Rc::clone(&self.prepared);
        let active_tile = Rc::clone(&self.active_tile);
        let active_icon = Rc::clone(&self.active_icon);
        source.connect_drag_begin(move |_, drag| {
            let Some(preview) = prepared.borrow().clone() else {
                return;
            };
            dismiss_last_media_drag_icon();
            active_tile.borrow_mut().take();
            let cover = match preview.artwork {
                PlaylistDragPreviewArtwork::Resident(artwork) => artwork.map(|artwork| {
                    let cover = gtk::Picture::for_paintable(&artwork);
                    cover.set_can_shrink(true);
                    cover.set_content_fit(gtk::ContentFit::Cover);
                    cover.upcast()
                }),
                PlaylistDragPreviewArtwork::CacheOnly { artwork, binding } => {
                    artwork.upgrade().map(|artwork| {
                        let tile = ArtworkTile::new(PLAYLIST_DRAG_ICON_COVER_SIZE);
                        artwork.bind_cache_only_artwork_tile(
                            &tile,
                            binding,
                            PLAYLIST_DRAG_ICON_COVER_SIZE,
                        );
                        let widget = tile.widget();
                        active_tile.replace(Some(tile));
                        widget
                    })
                }
            };
            let icon = compact_playlist_drag_icon(cover, &preview.title);
            let drag_icon = gtk::DragIcon::for_drag(drag);
            drag_icon.set_child(Some(&icon));
            drag_icon.set_visible(true);
            active_icon.replace(Some(drag_icon.downgrade()));
            LAST_MEDIA_DRAG_ICON.with(|last| {
                last.replace(Some(drag_icon.downgrade()));
            });

            // These lower-level notifications also cover a drag whose original
            // list item/controller has been removed during a catalog refresh.
            // Bind each callback to that drag's icon, not the next drag's.
            let weak = drag_icon.downgrade();
            drag.connect_drop_performed(move |_| {
                if let Some(icon) = weak.upgrade() {
                    dismiss_drag_icon(&icon);
                }
            });
            let weak = drag_icon.downgrade();
            drag.connect_dnd_finished(move |_| {
                if let Some(icon) = weak.upgrade() {
                    dismiss_drag_icon(&icon);
                }
            });
            let weak = drag_icon.downgrade();
            drag.connect_cancel(move |_, _| {
                if let Some(icon) = weak.upgrade() {
                    dismiss_drag_icon(&icon);
                }
            });
            drag.set_hotspot(
                PLAYLIST_DRAG_ICON_COVER_SIZE / 2,
                PLAYLIST_DRAG_ICON_COVER_SIZE / 2,
            );
        });
        let finished = self.clone();
        source.connect_drag_end(move |_, _, _| finished.clear());
        let cancelled = self.clone();
        source.connect_drag_cancel(move |_, _, _| {
            cancelled.clear();
            // Preserve GTK's default cancellation behavior and drag semantics.
            false
        });
    }

    pub fn prepare(&self, title: String, artwork: Option<gtk::gdk::Paintable>) {
        self.prepared.replace(Some(PlaylistDragPreview {
            title,
            artwork: PlaylistDragPreviewArtwork::Resident(artwork),
        }));
    }

    pub fn prepare_cache_only(
        &self,
        artwork: &Rc<crate::widgets::artwork::ArtworkState>,
        title: String,
        binding: ArtworkBinding,
    ) {
        self.prepared.replace(Some(PlaylistDragPreview {
            title,
            artwork: PlaylistDragPreviewArtwork::CacheOnly {
                artwork: Rc::downgrade(artwork),
                binding,
            },
        }));
    }

    pub fn clear(&self) {
        if let Some(icon) = self.active_icon.borrow_mut().take().and_then(|weak| weak.upgrade()) {
            dismiss_drag_icon(&icon);
        }
        self.prepared.borrow_mut().take();
        self.active_tile.borrow_mut().take();
    }
}

#[derive(Clone)]
pub enum MediaDragSource {
    Target {
        target: PlayTarget,
        playlist_origin: Option<Option<library::PlaylistFolderKey>>,
    },
    // Only menu actions on an already resolved folder route use this capture.
    ScopedFolder {
        target: PlayTarget,
        selected: rufin_core::runtime::SelectedLibrary,
    },
    Targets {
        targets: CollectionTargets,
    },
    Selection(TrackSelectionSnapshot),
    PlaylistEntries(PlaylistEntrySelectionSnapshot),
    MediaUris(std::sync::Arc<[String]>),
    Queue {
        selection: rufin_core::playback::QueueSelection,
        media_uris: std::sync::Arc<[String]>,
    },
}

impl MediaDragSource {
    pub fn is_same_playlist(&self, playlist: library::PlaylistKey) -> bool {
        use rufin_core::route::Route;
        match self {
            Self::PlaylistEntries(selection) => selection.playlist == playlist,
            Self::Target { target: PlayTarget::Route(Route::PlaylistDetail(key)), .. } => *key == playlist,
            _ => false,
        }
    }

    pub fn capture_target(target: PlayTarget) -> Self {
        Self::Target { target, playlist_origin: None }
    }

    pub fn playlist_occurrence(target: PlayTarget, parent: Option<library::PlaylistFolderKey>) -> Self {
        Self::Target { target, playlist_origin: Some(parent) }
    }

    pub fn selection(selection: TrackSelectionSnapshot) -> Self {
        Self::Selection(selection)
    }

    pub fn media_uris(media_uris: impl IntoIterator<Item = String>) -> Self {
        Self::MediaUris(media_uris.into_iter().collect::<Vec<_>>().into())
    }

    pub fn playlist_entries(selection: PlaylistEntrySelectionSnapshot) -> Self {
        Self::PlaylistEntries(selection)
    }
}

/// Album and artist cards no longer start media drags. This is deliberately separate
/// from playback targets, which are also used by context menus and keyboard actions.
pub(crate) fn media_target_can_drag(target: &PlayTarget) -> bool {
    use rufin_core::route::Route;
    !matches!(
        target,
        PlayTarget::Route(
            Route::AlbumDetail(_)
                | Route::ArtistDetail(_)
                | Route::AlbumArtistDetail(_)
                | Route::ArtistDiscography(_)
                | Route::AlbumArtistDiscography(_)
        )
    )
}

fn media_source_can_drag(source: &MediaDragSource) -> bool {
    match source {
        MediaDragSource::Target { target, .. } => media_target_can_drag(target),
        MediaDragSource::Targets {
            targets: CollectionTargets::Ready(targets),
        } => targets.iter().all(media_target_can_drag),
        MediaDragSource::Targets {
            targets: CollectionTargets::Parents(reads),
        } => reads.iter().all(|(read, _)| {
            !matches!(
                read.kind.rows(),
                library::CatalogKind::Album | library::CatalogKind::Artist
            )
        }),
        _ => true,
    }
}

pub fn media_drag_content_provider(source: MediaDragSource) -> gtk::gdk::ContentProvider {
    let payload = glib::BoxedAnyObject::new(source);
    gtk::gdk::ContentProvider::for_value(&payload.to_value())
}

pub fn media_drag_source(value: &glib::Value) -> Option<MediaDragSource> {
    let payload = value.get::<glib::BoxedAnyObject>().ok()?;
    Some(payload.try_borrow::<MediaDragSource>().ok()?.clone())
}

pub fn install_compact_media_drag_source(
    target: &impl IsA<gtk::Widget>,
    artwork: &impl IsA<gtk::Widget>,
    current: impl Fn() -> Option<(MediaDragSource, String)> + 'static,
) {
    let preview = MediaDragPreviewBinding::default();
    let source = gtk::DragSource::builder()
        .actions(gtk::gdk::DragAction::COPY)
        .build();
    source.set_propagation_phase(gtk::PropagationPhase::Capture);
    let prepare_preview = preview.clone();
    let weak_artwork = artwork.as_ref().downgrade();
    let drag_widget = target.as_ref().downgrade();
    source.connect_prepare(move |_, _, _| {
        prepare_preview.clear();
        let (source, title) = current()?;
        let source = capture_collection_selection(source, &drag_widget)?;
        let artwork = weak_artwork.upgrade().and_then(|artwork| {
            match artwork.downcast::<gtk::Picture>() {
                Ok(picture) => picture.paintable(),
                // Freeze the displayed collage without retaining the recycled cell.
                Err(widget) => Some(gtk::WidgetPaintable::new(Some(&widget)).current_image()),
            }
        });
        prepare_preview.prepare(title, artwork);
        Some(media_drag_content_provider(source))
    });
    preview.connect(&source);
    target.as_ref().add_controller(source);
}

pub fn install_media_drag_source(
    target: &impl IsA<gtk::Widget>,
    current: impl Fn() -> Option<(MediaDragSource, String)> + 'static,
) {
    let preview = MediaDragPreviewBinding::default();
    let source = gtk::DragSource::builder()
        .actions(gtk::gdk::DragAction::COPY)
        .build();
    source.set_propagation_phase(gtk::PropagationPhase::Capture);
    let prepare_preview = preview.clone();
    let drag_widget = target.as_ref().downgrade();
    source.connect_prepare(move |_, _, _| {
        prepare_preview.clear();
        let (source, title) = current()?;
        let source = capture_collection_selection(source, &drag_widget)?;
        prepare_preview.prepare(title, None);
        Some(media_drag_content_provider(source))
    });
    preview.connect(&source);
    target.as_ref().add_controller(source);
}

fn capture_collection_selection(
    source: MediaDragSource,
    widget: &glib::WeakRef<gtk::Widget>,
) -> Option<MediaDragSource> {
    if !media_source_can_drag(&source) {
        return None;
    }
    if matches!(&source, MediaDragSource::Target { playlist_origin: Some(_), .. }) {
        return Some(source);
    }
    let MediaDragSource::Target { target, .. } = &source else {
        return Some(source);
    };
    let Some(widget) = widget.upgrade() else {
        return Some(source);
    };
    let selection = selected_collection_targets(&widget, target)
        .map(|targets| MediaDragSource::Targets { targets })
        .unwrap_or(source);
    media_source_can_drag(&selection).then_some(selection)
}

pub fn selected_collection_targets(
    widget: &gtk::Widget,
    target: &PlayTarget,
) -> Option<CollectionTargets> {
    let selection = widget
        .ancestor(gtk::GridView::static_type())
        .and_downcast::<gtk::GridView>()
        .and_then(|grid| grid.model())
        .or_else(|| {
            widget
                .ancestor(gtk::ColumnView::static_type())
                .and_downcast::<gtk::ColumnView>()
                .and_then(|table| table.model())
        })
        .or_else(|| {
            widget
                .ancestor(gtk::ListView::static_type())
                .and_downcast::<gtk::ListView>()
                .and_then(|list| list.model())
        });
    let selection = selection?;
    let positions = selection.selection();
    if positions.size() < 2 {
        return None;
    }
    selection
        .downcast_ref::<crate::widgets::selection::PositionSelectionModel>()
        .and_then(|selection| selection.collection_selection(target, &positions))
}

fn compact_playlist_drag_icon(cover: Option<gtk::Widget>, title: &str) -> gtk::Widget {
    let root = gtk::Overlay::new();
    root.add_css_class("card");
    root.add_css_class("playlist-drag-preview");
    root.set_overflow(gtk::Overflow::Hidden);
    let measure = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    measure.set_size_request(PLAYLIST_DRAG_ICON_WIDTH, PLAYLIST_DRAG_ICON_COVER_SIZE + 8);
    measure.set_can_target(false);
    measure.set_accessible_role(gtk::AccessibleRole::Presentation);
    root.set_child(Some(&measure));

    let content = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    content.set_margin_top(4);
    content.set_margin_bottom(4);
    content.set_margin_start(4);
    content.set_margin_end(4);

    let cover: gtk::Widget = cover.unwrap_or_else(|| {
        let cover = gtk::Image::from_icon_name("rufin-tracks-symbolic");
        cover.add_css_class("muted");
        cover.set_pixel_size(20);
        cover.upcast()
    });
    let cover_slot = gtk::Overlay::new();
    cover_slot.set_overflow(gtk::Overflow::Hidden);
    let cover_measure = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    cover_measure.set_size_request(PLAYLIST_DRAG_ICON_COVER_SIZE, PLAYLIST_DRAG_ICON_COVER_SIZE);
    cover_measure.set_can_target(false);
    cover_measure.set_accessible_role(gtk::AccessibleRole::Presentation);
    cover_slot.set_child(Some(&cover_measure));
    cover.set_hexpand(true);
    cover.set_vexpand(true);
    cover.set_halign(gtk::Align::Fill);
    cover.set_valign(gtk::Align::Fill);
    cover_slot.add_overlay(&cover);
    cover_slot.set_measure_overlay(&cover, false);
    cover_slot.set_clip_overlay(&cover, true);
    content.append(&cover_slot);

    let title = gtk::Label::new(Some(title));
    title.add_css_class("heading");
    title.set_hexpand(true);
    title.set_xalign(0.0);
    title.set_max_width_chars(18);
    title.set_ellipsize(gtk::pango::EllipsizeMode::End);
    content.append(&title);
    root.add_overlay(&content);
    root.set_measure_overlay(&content, false);
    root.set_clip_overlay(&content, true);
    root.upcast()
}

impl MediaDragSource {
    /// The tracks it holds for `scope`; a collection that holds nothing adds none.
    pub async fn track_selection(
        &self,
        source: &rufin_core::runtime::SourceHandle,
        scope: rufin_core::view::SelectionScope,
    ) -> Result<library::MemberSelection, String> {
        let gone = || "Nothing here".to_string();
        match self {
            Self::MediaUris(uris)
            | Self::Queue {
                media_uris: uris, ..
            } => Ok(library::MemberSelection::Uris((uris.to_vec()).into())),
            Self::Selection(TrackSelectionSnapshot { input, .. })
            | Self::PlaylistEntries(PlaylistEntrySelectionSnapshot { input, .. }) => {
                Ok(input.clone())
            }
            Self::Target { target, .. } => target_selection(source, target, scope)
                .await?
                .ok_or_else(gone),
            Self::ScopedFolder { target, selected } => {
                let current = || rufin_core::runtime::SelectedLibrary::same(
                    Some(selected), source.selected_library().as_ref(), true,
                );
                if !current() { return Err(localization::tr("Select the original source and music folder")); }
                let result = source.target_selection(target, Some(selected), scope,
                    &library::ReadCancellation::new()).await.map_err(|error| error.to_string())?;
                if !current() { return Err(localization::tr("Select the original source and music folder")); }
                result.ok_or_else(gone)
            }
            Self::Targets {
                targets: CollectionTargets::Ready(targets),
            } => {
                let mut selections = Vec::new();
                for target in targets {
                    selections.extend(target_selection(source, target, scope).await?);
                }
                Ok(library::MemberSelection::Concat(selections))
            }
            Self::Targets {
                targets: CollectionTargets::Parents(reads),
            } => Ok(library::MemberSelection::Concat(
                reads
                    .iter()
                    .map(|(read, ranges)| {
                        source.list_selection(read.clone(), ranges.clone(), scope)
                    })
                    .collect(),
            )),
        }
    }

    pub async fn playlist_input(
        &self,
        catalog: &library::Catalog,
        source: &rufin_core::runtime::SourceHandle,
    ) -> Result<(library::MemberSelection, String, Vec<String>), String> {
        let selection = self
            .track_selection(source, rufin_core::view::SelectionScope::Page)
            .await?;
        let preview = rufin_core::feedback::operation_preview(catalog, &selection).await?;
        Ok((selection, preview.title, preview.preview_uris))
    }

    pub async fn play_request(
        &self,
        source: &rufin_core::runtime::SourceHandle,
    ) -> Result<PlayRequest, String> {
        let placement = rufin_core::playback::QueuePlacement::Now;
        Ok(match self {
            Self::Target { target, .. } => target_request(source, target, placement).await?,
            Self::ScopedFolder { .. } | Self::Targets { .. } => PlayRequest::tracks(
                self.track_selection(source, rufin_core::view::SelectionScope::Page)
                    .await?,
                placement,
            ),
            Self::Selection(selection) => PlayRequest::tracks(selection.input.clone(), placement),
            Self::PlaylistEntries(selection) => {
                PlayRequest::tracks(selection.input.clone(), placement)
            }
            Self::MediaUris(order)
            | Self::Queue {
                media_uris: order, ..
            } => PlayRequest::uris(order.to_vec(), placement),
        })
    }
}

/// What playing `target` queues in the selected library, as core reads it.
async fn target_request(
    source: &rufin_core::runtime::SourceHandle,
    target: &PlayTarget,
    placement: rufin_core::playback::QueuePlacement,
) -> Result<PlayRequest, String> {
    let selected = source.selected_library();
    source
        .play_target(
            target,
            selected.as_ref(),
            placement,
            false,
            &library::ReadCancellation::new(),
        )
        .await
        .map_err(|error| error.to_string())
}

/// The tracks `target` holds for `scope` in the selected library, as core reads it.
async fn target_selection(
    source: &rufin_core::runtime::SourceHandle,
    target: &PlayTarget,
    scope: rufin_core::view::SelectionScope,
) -> Result<Option<library::MemberSelection>, String> {
    let selected = source.selected_library();
    source
        .target_selection(
            target,
            selected.as_ref(),
            scope,
            &library::ReadCancellation::new(),
        )
        .await
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn playlist_drag_value_roundtrips_the_media_uris() {
        let expected = std::sync::Arc::<[String]>::from([
            "https://example.test/three".to_string(),
            "https://example.test/five".to_string(),
        ]);
        let payload = glib::BoxedAnyObject::new(MediaDragSource::MediaUris(expected.clone()));
        let decoded = media_drag_source(&payload.to_value()).expect("scoped playlist drag source");
        let MediaDragSource::MediaUris(decoded) = decoded else {
            panic!("track selection source");
        };
        assert_eq!(decoded, expected);
    }
}
