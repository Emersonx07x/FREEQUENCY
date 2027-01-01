//! Inline navigation over the resident playlist catalog. Only row names and
//! memberships are read until a user opens a page or context menu.
use std::{cell::{Cell, RefCell}, collections::{HashMap, HashSet, VecDeque}, rc::Rc};

use adw::prelude::*;
use gtk::{gio, glib};
use library::{Item, PlaylistFolderKey, SidebarPlaylistEntry, SourceKey};
use localization::{msgid, tr};
use sources::SourceId;
use rufin_core::{route::Route, settings::{SidebarRouteItem, SidebarSettings, sidebar::SidebarPlaylistOrder}};
use crate::widgets::{mounted_route::{ItemScrollPosition, NativeListScroll}, media_drag::{MediaDragSource, media_drag_source}, selection::PlayTarget, interactions::ContextMenuSurface};
use super::{Shell, layout::{ActiveLayoutProfile, ResolvedLeftSidebarMode, ShellAllocationOwner}};

#[derive(Clone, Debug, Eq, PartialEq)]
struct TreeRow {
    entry: SidebarPlaylistEntry,
    parent: Option<PlaylistFolderKey>,
    depth: usize,
    expanded: bool,
    filtering: bool,
}

impl TreeRow {
    fn route(&self) -> Option<Route> {
        Some(match self.entry.item {
            Item::Playlist(key) => Route::PlaylistDetail(key),
            Item::Smart(key) => Route::SmartPlaylistDetail(key),
            Item::PlaylistFolder(key) => Route::PlaylistFolder { key, smart: false },
            _ => return None,
        })
    }
}

/// Stable order IDs distinguish folder, smart and regular playlist object IDs.
fn order_id(entry: &SidebarPlaylistEntry) -> String {
    let kind = match entry.item {
        Item::PlaylistFolder(_) => "folder",
        Item::Smart(_) => "smart",
        _ => "playlist",
    };
    format!("{kind}:{}", entry.object_id)
}

fn project(
    entries: &[SidebarPlaylistEntry],
    settings: &SidebarSettings,
    source: Option<&SourceId>,
    query: &str,
) -> Vec<TreeRow> {
    project_folded(entries, settings, source, &names::folded(query.trim()))
}

fn project_folded(
    entries: &[SidebarPlaylistEntry],
    settings: &SidebarSettings,
    source: Option<&SourceId>,
    query: &str,
) -> Vec<TreeRow> {
    let matches = |entry: &SidebarPlaylistEntry| {
        query.is_empty() || names::folded(&entry.name).contains(query)
    };
    let expanded_ids = settings.expanded_playlist_folders.iter().map(String::as_str)
        .collect::<HashSet<_>>();
    // Only group visible memberships during ordinary browsing. Search still
    // traverses closed folders, since their children can be results.
    let expanded_keys = entries.iter().filter_map(|entry| {
        if let Item::PlaylistFolder(key) = entry.item
            && expanded_ids.contains(entry.object_id.as_str())
        {
            Some(key)
        } else {
            None
        }
    }).collect::<HashSet<_>>();
    let mut roots = Vec::new();
    let mut members: HashMap<PlaylistFolderKey, Vec<&SidebarPlaylistEntry>> = HashMap::new();
    // Determine matching ancestors once. Search includes the path to each matching leaf.
    let parents = entries.iter().filter_map(|entry| match entry.item {
        Item::PlaylistFolder(key) => Some((key, entry.folders.first().copied())),
        _ => None,
    }).collect::<HashMap<_, _>>();
    let mut visible = HashSet::new();
    if !query.is_empty() {
        for entry in entries.iter().filter(|entry| matches(entry)) {
            if let Item::PlaylistFolder(key) = entry.item { visible.insert(key); }
            for mut parent in entry.folders.iter().copied() {
                while visible.insert(parent) {
                    let Some(next) = parents.get(&parent).copied().flatten() else { break };
                    parent = next;
                }
            }
        }
    }
    for entry in entries {
        if entry.folders.is_empty() {
            roots.push(entry);
        } else {
            for key in &entry.folders {
                if !query.is_empty() || expanded_keys.contains(key) {
                    members.entry(*key).or_default().push(entry);
                }
            }
        }
    }
    // Construct ranks once, not on each comparison. Unranked new entries follow
    // existing custom ones in the same default folders-first/alphabetical order.
    let ranks = settings.playlist_tree_orders.iter()
        .filter(|group| group.source_id.as_ref() == source)
        .filter(|group| group.parent_id.as_deref().is_none_or(|id|
            !query.is_empty() || expanded_ids.contains(id)))
        .map(|group| (group.parent_id.as_deref(), group.entries.iter().enumerate()
            .map(|(index, id)| (id.as_str(), index)).collect::<HashMap<_, _>>()))
        .collect::<HashMap<_, _>>();
    let order = |rows: &mut Vec<&SidebarPlaylistEntry>, parent: Option<&str>| {
        let group = ranks.get(&parent);
        rows.sort_by_cached_key(|entry| {
            let id = order_id(entry);
            let rank = group.and_then(|ranks| ranks.get(id.as_str())).copied().unwrap_or(usize::MAX);
            (rank, !matches!(entry.item, Item::PlaylistFolder(_)), names::folded(&entry.name), id)
        });
    };
    order(&mut roots, None);
    let mut rows = Vec::new();
    let mut pending = roots.into_iter().rev().map(|entry| (entry, None, 0_usize, false)).collect::<Vec<_>>();
    let mut visited = HashSet::new();
    while let Some((entry, parent, depth, ancestor_matches)) = pending.pop() {
        if let Item::PlaylistFolder(key) = entry.item {
            if !visited.insert(key) { continue; }
            let own_matches = matches(entry) || ancestor_matches;
            if !query.is_empty() && !own_matches && !visible.contains(&key) { continue; }
            let expanded = !query.is_empty() || expanded_keys.contains(&key);
            rows.push(TreeRow { entry: entry.clone(), parent, depth, expanded, filtering: !query.is_empty() });
            if expanded {
                let mut children = members.remove(&key).unwrap_or_default();
                order(&mut children, Some(&entry.object_id));
                pending.extend(children.into_iter().rev().map(|child| (child, Some(key), depth + 1, own_matches)));
            }
        } else if ancestor_matches || matches(entry) {
            rows.push(TreeRow { entry: entry.clone(), parent, depth, expanded: false, filtering: false });
        }
    }
    rows
}

/// Identity of the one resident projection. Compare borrowed inputs first;
/// clone only the relevant preferences when a projection is actually rebuilt.
struct ProjectionStamp {
    generation: u64,
    source: Option<SourceId>,
    query: String,
    expanded_folders: Vec<String>,
    orders: Vec<SidebarPlaylistOrder>,
}

impl ProjectionStamp {
    fn new(generation: u64, source: Option<SourceId>, query: String, settings: &SidebarSettings) -> Self {
        let orders = settings.playlist_tree_orders.iter()
            .filter(|group| group.source_id.as_ref() == source.as_ref()).cloned().collect();
        Self { generation, source, query, expanded_folders: settings.expanded_playlist_folders.clone(), orders }
    }

    fn matches(&self, generation: u64, source: Option<&SourceId>, query: &str, settings: &SidebarSettings) -> bool {
        self.generation == generation && self.source.as_ref() == source && self.query == query
            && (!query.is_empty() || self.expanded_folders == settings.expanded_playlist_folders)
            && self.orders.iter().eq(settings.playlist_tree_orders.iter()
                .filter(|group| group.source_id.as_ref() == source))
    }
}

/// Catalog iteration order is not a UI input. Preserve the existing resident
/// entries when a feed changes counts or the underlying map's iteration order.
fn same_catalog_entries(old: &[SidebarPlaylistEntry], new: &[SidebarPlaylistEntry]) -> bool {
    if old == new { return true; }
    if old.len() != new.len() { return false; }
    let mut by_item = old.iter().map(|entry| (entry.item, entry)).collect::<HashMap<_, _>>();
    by_item.len() == old.len()
        && new.iter().all(|entry| by_item.remove(&entry.item) == Some(entry))
}

#[derive(Clone, Copy)]
enum OrderChange { Up, Down, First, Last, Reset }

fn move_sibling(ids: &mut Vec<String>, id: &str, change: OrderChange) -> bool {
    let Some(index) = ids.iter().position(|entry| entry == id) else { return false };
    let next = match change {
        OrderChange::Up => index.saturating_sub(1),
        OrderChange::Down => (index + 1).min(ids.len().saturating_sub(1)),
        OrderChange::First => 0,
        OrderChange::Last => ids.len().saturating_sub(1),
        OrderChange::Reset => return false,
    };
    if index == next { return false; }
    let entry = ids.remove(index);
    ids.insert(next, entry);
    true
}

fn source_id(shell: &Shell) -> Option<SourceId> {
    shell.products.source.selected_library().map(|selected| selected.source_id)
}

fn parent_id(entries: &[SidebarPlaylistEntry], parent: Option<PlaylistFolderKey>) -> Option<Option<String>> {
    match parent {
        None => Some(None),
        Some(key) => entries.iter().find(|entry| entry.item == Item::PlaylistFolder(key))
            .map(|entry| Some(entry.object_id.clone())),
    }
}

// The outer navigation may scroll below its minimum. Reserve at most two
// compact logical rows for the inner list in that fallback, never a fixed maximum.
const BROWSE_ROW_MIN_HEIGHT: i32 = 26;

fn browse_min_height(rows: usize) -> i32 {
    rows.min(2) as i32 * BROWSE_ROW_MIN_HEIGHT
}

/// Identity of a rendered occurrence, not its transient index. A playlist
/// appearing in two folders has two distinct anchors.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Occurrence {
    item: Item,
    parent: Option<PlaylistFolderKey>,
}

impl Occurrence {
    fn of(row: &TreeRow) -> Self {
        Self { item: row.entry.item, parent: row.parent }
    }

    fn position(self, rows: &[TreeRow]) -> Option<u32> {
        rows.iter().position(|row| Self::of(row) == self).map(|index| index as u32)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Viewport {
    value: f64,
    anchor: Option<(Occurrence, f64)>,
    selected: Option<Occurrence>,
}

impl Default for Viewport {
    fn default() -> Self {
        Self { value: 0.0, anchor: None, selected: None }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ViewportKey {
    source: Option<SourceKey>,
    profile: ActiveLayoutProfile,
}

// Session-only navigation memory, bounded independently of playlist count.
const VIEWPORT_MEMORY_CAPACITY: usize = 64;
#[derive(Default)]
struct ViewportMemory(VecDeque<(ViewportKey, Viewport)>);

impl ViewportMemory {
    fn remember(&mut self, key: ViewportKey, saved: Viewport) {
        self.0.retain(|(candidate, _)| *candidate != key);
        self.0.push_back((key, saved));
        while self.0.len() > VIEWPORT_MEMORY_CAPACITY {
            let _ = self.0.pop_front();
        }
    }

    fn recall(&mut self, key: ViewportKey) -> Option<Viewport> {
        let index = self.0.iter().position(|(candidate, _)| *candidate == key)?;
        let entry = self.0.remove(index)?;
        self.0.push_back(entry);
        Some(entry.1)
    }
}

#[derive(Clone, Copy)]
struct PendingViewport {
    saved: Viewport,
    // One native scroll request, then one opportunity to align the row.
    requested: bool,
}

impl From<Viewport> for PendingViewport {
    fn from(saved: Viewport) -> Self {
        Self { saved, requested: false }
    }
}

/// One model and one virtualized view, retained while the sidebar is collapsed.
pub(super) struct PlaylistTree {
    pub(super) root: gtk::Box,
    search: gtk::SearchEntry,
    list: gtk::ListView,
    scroller: gtk::ScrolledWindow,
    scroll_owner: ShellAllocationOwner,
    pending_scroll: Cell<Option<PendingViewport>>,
    memory: RefCell<ViewportMemory>,
    profile: Cell<Option<ActiveLayoutProfile>>,
    projected_query: RefCell<String>,
    last_viewport: Cell<Option<Viewport>>,
    native_scroll: NativeListScroll,
    bound_items: Rc<RefCell<Vec<glib::WeakRef<gtk::ListItem>>>>,
    empty: gtk::Label,
    loaded: Cell<bool>,
    store: gio::ListStore,
    selection: gtk::SingleSelection,
    entries: RefCell<Vec<SidebarPlaylistEntry>>,
    entries_generation: Cell<u64>,
    projection_stamp: RefCell<Option<ProjectionStamp>>,
    projected: RefCell<Vec<TreeRow>>,
    scope: Cell<Option<Option<SourceKey>>>,
    revision: Cell<u64>,
    dirty: Cell<bool>,
    reading: Cell<bool>,
}

impl PlaylistTree {
    pub(super) fn new(root: gtk::Box) -> Self {
        root.set_spacing(3);
        root.add_css_class("freequency-playlist-tree");
        root.set_visible(false);
        let header = gtk::Box::new(gtk::Orientation::Horizontal, 3);
        let search = gtk::SearchEntry::new();
        search.set_hexpand(true);
        search.set_width_request(1);
        search.set_placeholder_text(Some(&tr("Search")));
        crate::widgets::controls::configure_search_entry(&search);
        header.append(&search);
        let commands = gio::Menu::new();
        for (title, action) in [
            ("New Playlist", "win.new-playlist"),
            ("New Smart Playlist", "win.new-smart-playlist"),
            ("New folder", "win.new-playlist-folder"),
            ("Smart Playlists", "win.navigate-smart-playlists"),
        ] {
            commands.append(Some(&tr(title)), Some(action));
        }
        let create = gtk::MenuButton::builder()
            .icon_name("rufin-list-add-symbolic")
            .tooltip_text(tr("New Playlist"))
            .menu_model(&commands)
            .build();
        header.append(&create);
        root.append(&header);

        let store = gio::ListStore::new::<glib::BoxedAnyObject>();
        let selection = gtk::SingleSelection::new(Some(store.clone()));
        selection.set_autoselect(false);
        selection.set_can_unselect(true);
        let list = gtk::ListView::new(Some(selection.clone()), None::<gtk::ListItemFactory>);
        list.set_single_click_activate(true);
        list.add_css_class("freequency-playlist-tree-list");
        // The minimum-policy outer viewport allocates its actual available height.
        // The list grows to its natural height when there is room, otherwise the
        // inner scroller takes what the other navigation rows leave it.
        list.set_vscroll_policy(gtk::ScrollablePolicy::Minimum);
        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vscrollbar_policy(gtk::PolicyType::Automatic)
            .overlay_scrolling(true)
            .propagate_natural_height(true)
            .min_content_height(0)
            .max_content_height(-1)
            .vexpand(false)
            .child(&list)
            .build();
        scroller.add_css_class("sidebar-scroller");
        // Reuse the shell's post-allocation hook to restore a hidden tree's
        // position once, after GTK has established the scroll range.
        let scroll_owner = ShellAllocationOwner::new(&scroller);
        scroll_owner.set_vexpand(false);
        scroll_owner.set_visible(false);
        root.append(&scroll_owner);
        let empty = gtk::Label::new(None);
        empty.add_css_class("dim-label");
        empty.set_visible(false);
        root.append(&empty);
        let bound_items = Rc::new(RefCell::new(Vec::<glib::WeakRef<gtk::ListItem>>::new()));
        let items = Rc::clone(&bound_items);
        let native_scroll = NativeListScroll::new(list.clone(), Rc::new(move || {
            items.borrow().iter().filter_map(|item| {
                let item = item.upgrade()?;
                item.item()?;
                Some((item.position(), item.child()?))
            }).collect()
        }), false);
        Self { root, search, list, scroller, scroll_owner, pending_scroll: Cell::new(None),
            memory: RefCell::default(), profile: Cell::new(None), projected_query: RefCell::default(),
            last_viewport: Cell::new(None), native_scroll, bound_items,
            empty, loaded: Cell::new(false), store, selection, entries: RefCell::default(),
            entries_generation: Cell::new(0), projection_stamp: RefCell::default(),
            projected: RefCell::default(), scope: Cell::new(None), revision: Cell::new(0),
            dirty: Cell::new(true), reading: Cell::new(false) }
    }

    pub(super) fn install(shell: &Rc<Shell>) {
        let tree = &shell.navigation_view.playlist_tree;
        let weak = Rc::downgrade(shell);
        tree.scroll_owner.set_after_allocate(move |_, height| {
            if let Some(shell) = weak.upgrade() {
                let tree = &shell.navigation_view.playlist_tree;
                if tree.restore_scroll_after_allocate(height) {
                    let weak = Rc::downgrade(&shell);
                    // A single deferred allocation after GTK's native scroll request.
                    glib::idle_add_local_once(move || {
                        if let Some(shell) = weak.upgrade() {
                            let tree = &shell.navigation_view.playlist_tree;
                            if tree.pending_scroll.get().is_some_and(|pending| pending.requested) {
                                tree.scroll_owner.queue_allocate();
                            }
                        }
                    });
                }
            }
        });
        let factory = gtk::SignalListItemFactory::new();
        let items = Rc::clone(&tree.bound_items);
        factory.connect_setup(move |_, object| {
            if let Some(item) = object.downcast_ref::<gtk::ListItem>() {
                let mut items = items.borrow_mut();
                items.retain(|item| item.upgrade().is_some());
                items.push(item.downgrade());
            }
        });
        let weak = Rc::downgrade(shell);
        factory.connect_bind(move |_, object| {
            let Some(shell) = weak.upgrade() else { return };
            let Some(item) = object.downcast_ref::<gtk::ListItem>() else { return };
            let Some(data) = item.item().and_downcast::<glib::BoxedAnyObject>() else { return };
            let row = data.borrow::<TreeRow>().clone();
            item.set_child(Some(&tree_row(&shell, row)));
        });
        factory.connect_unbind(|_, object| {
            if let Some(item) = object.downcast_ref::<gtk::ListItem>() {
                item.set_child(None::<&gtk::Widget>);
            }
        });
        tree.list.set_factory(Some(&factory));
        let weak = Rc::downgrade(shell);
        tree.list.connect_activate(move |_, index| {
            let Some(shell) = weak.upgrade() else { return };
            let route = shell.navigation_view.playlist_tree.projected.borrow()
                .get(index as usize).and_then(TreeRow::route);
            if let Some(route) = route {
                shell.navigate(route);
            }
        });
        let weak = Rc::downgrade(shell);
        tree.search.connect_search_changed(move |_| {
            if let Some(shell) = weak.upgrade() {
                shell.navigation_view.playlist_tree.render(&shell);
            }
        });
        let weak = Rc::downgrade(shell);
        shell.chrome.window.connect_unmap(move |_| {
            if let Some(shell) = weak.upgrade() {
                shell.prepare_sidebar_navigation_restore();
            }
        });
        let weak = Rc::downgrade(shell);
        tree.root.connect_map(move |_| {
            if let Some(shell) = weak.upgrade() {
                shell.resume_sidebar_navigation_restore();
            }
        });
        let weak = Rc::downgrade(shell);
        tree.list.connect_notify_local(Some("scale-factor"), move |_, _| {
            if let Some(shell) = weak.upgrade() {
                let tree = &shell.navigation_view.playlist_tree;
                tree.prepare_geometry_restore();
                tree.scroll_owner.queue_allocate();
            }
        });
    }

    fn enabled(shell: &Shell) -> bool {
        let settings = shell.settings.current.borrow();
        settings.sidebar.playlist_tree_expanded
            && settings.sidebar.route_items.iter().any(|entry| entry.visible && entry.item == SidebarRouteItem::Playlists)
            && shell.left_sidebar_mode() == ResolvedLeftSidebarMode::Full
    }

    pub(super) fn sync(shell: &Rc<Shell>) {
        Self::sync_for_profile(shell, shell.active_layout_profile());
    }

    pub(super) fn profile_changed(&self, profile: ActiveLayoutProfile) -> bool {
        self.profile.get() != Some(profile)
    }

    pub(super) fn sync_for_profile(shell: &Rc<Shell>, profile: ActiveLayoutProfile) {
        let tree = &shell.navigation_view.playlist_tree;
        let scope = shell.products.source.selected_library().map(|selected| selected.source_key);
        let scope_changed = tree.scope.get() != Some(scope);
        let context_changed = scope_changed || tree.profile_changed(profile);
        if context_changed {
            tree.remember_current();
            tree.scope.set(Some(scope));
            tree.profile.set(Some(profile));
            tree.last_viewport.set(None);
            tree.pending_scroll.set(Some(tree.recall_current().unwrap_or_default().into()));
            if scope_changed {
                tree.loaded.set(false);
                tree.entries.borrow_mut().clear();
                tree.entries_generation.set(tree.entries_generation.get().wrapping_add(1));
                tree.invalidate();
            }
        }
        if !Self::enabled(shell) {
            if !context_changed && tree.root.is_visible() {
                tree.remember_current();
                tree.pending_scroll.set(tree.recall_current().map(Into::into));
            }
            tree.root.set_visible(false);
            return;
        }
        tree.root.set_visible(true);
        tree.render(shell);
        Self::read_if_needed(shell);
    }

    fn memory_key(&self) -> Option<ViewportKey> {
        Some(ViewportKey { source: self.scope.get()?, profile: self.profile.get()? })
    }

    fn recall_current(&self) -> Option<Viewport> {
        self.memory.borrow_mut().recall(self.memory_key()?)
    }

    fn capture_viewport(&self) -> Option<Viewport> {
        if !self.loaded.get() || !self.root.is_visible() || !self.scroll_owner.is_visible()
            || !self.projected_query.borrow().is_empty()
        {
            return None;
        }
        let adjustment = self.scroller.vadjustment();
        if adjustment.page_size() <= 0.0 {
            return self.last_viewport.get();
        }
        let rows = self.projected.borrow();
        let value = adjustment.value();
        let anchor = self.native_scroll.capture().and_then(|anchor|
            rows.get(anchor.position as usize).map(|row| (Occurrence::of(row), anchor.offset)))
            .or_else(|| self.last_viewport.get().filter(|saved| (saved.value - value).abs() < 0.5)
                .and_then(|saved| saved.anchor));
        Some(Viewport {
            value,
            anchor,
            selected: rows.get(self.selection.selected() as usize).map(Occurrence::of),
        })
    }

    fn remember_current(&self) {
        let Some(key) = self.memory_key() else { return };
        if !self.projected_query.borrow().is_empty() { return; }
        // A context transition may arrive before the previous restoration has
        // allocated. Keep its intended position rather than capturing stale rows.
        let saved = self.pending_scroll.get().map(|pending| pending.saved)
            .or_else(|| self.capture_viewport());
        if let Some(saved) = saved {
            self.memory.borrow_mut().remember(key, saved);
        }
    }

    fn prepare_geometry_restore(&self) {
        if self.pending_scroll.get().is_none() {
            if let Some(saved) = self.capture_viewport() {
                self.pending_scroll.set(Some(saved.into()));
            }
        }
    }

    // Returns true only for the first phase of an occurrence restoration.
    fn restore_scroll_after_allocate(&self, height: i32) -> bool {
        if !self.root.is_mapped() || !self.loaded.get() || height <= 0
            || !self.projected_query.borrow().is_empty()
        {
            return false;
        }
        let adjustment = self.scroller.vadjustment();
        if adjustment.page_size() <= 0.0 {
            return false;
        }
        let Some(mut pending) = self.pending_scroll.get() else {
            self.last_viewport.set(self.capture_viewport());
            return false;
        };
        let anchor = pending.saved.anchor.and_then(|(occurrence, offset)|
            occurrence.position(&self.projected.borrow()).map(|position| ItemScrollPosition {
                position, offset, query_position: None,
            }));
        if let Some(anchor) = anchor {
            if !pending.requested {
                pending.requested = true;
                self.pending_scroll.set(Some(pending));
                self.native_scroll.scroll_to(anchor.position);
                return true;
            }
            if self.native_scroll.restore_offset(anchor) {
                self.pending_scroll.set(None);
                self.last_viewport.set(self.capture_viewport());
                return false;
            }
        }
        // Deleted/hidden occurrence or not materialized by GTK: bounded fallback.
        self.pending_scroll.set(None);
        adjustment.set_value(super::route_position::clamp_route_position(
            pending.saved.value, adjustment.lower(), adjustment.upper(), adjustment.page_size(),
        ));
        self.last_viewport.set(self.capture_viewport());
        false
    }

    fn invalidate(&self) {
        self.dirty.set(true);
        self.revision.set(self.revision.get().wrapping_add(1));
    }

    pub(super) fn catalog_changed(shell: &Rc<Shell>) {
        shell.navigation_view.playlist_tree.invalidate();
        Self::sync(shell);
    }

    fn read_if_needed(shell: &Rc<Shell>) {
        let tree = &shell.navigation_view.playlist_tree;
        if !Self::enabled(shell) || !tree.dirty.get() || tree.reading.replace(true) {
            return;
        }
        tree.dirty.set(false);
        let revision = tree.revision.get();
        let catalog = shell.products.library.clone();
        let scope = tree.scope.get().flatten();
        let task = shell.products.runtime.spawn(async move { catalog.sidebar_playlist_entries(scope).await });
        let weak = Rc::downgrade(shell);
        glib::spawn_future_local(async move {
            let result = task.await;
            let Some(shell) = weak.upgrade() else { return };
            let tree = &shell.navigation_view.playlist_tree;
            tree.reading.set(false);
            if tree.revision.get() == revision {
                if let Ok(mut entries) = result {
                    for entry in &mut entries {
                        if matches!(entry.item, Item::Smart(_)) {
                            entry.name = rufin_core::playlists::smart_playlist_display_name(&entry.object_id, &entry.name);
                        }
                    }
                    tree.loaded.set(true);
                    let changed = !same_catalog_entries(&tree.entries.borrow(), &entries);
                    if changed {
                        tree.entries.replace(entries);
                        tree.entries_generation.set(tree.entries_generation.get().wrapping_add(1));
                    }
                    if Self::enabled(&shell) {
                        tree.render(&shell);
                    }
                } else {
                    // Retry only on the next explicit scope/feed/visibility event, not a loop.
                    tree.dirty.set(true);
                    return;
                }
            }
            Self::read_if_needed(&shell);
        });
    }

    fn render(&self, shell: &Shell) {
        if !Self::enabled(shell) {
            return;
        }
        let query = names::folded(self.search.text().trim());
        let source = source_id(shell);
        let generation = self.entries_generation.get();
        let next = {
            let settings = shell.settings.current.borrow();
            let unchanged = self.projection_stamp.borrow().as_ref().is_some_and(|stamp|
                stamp.matches(generation, source.as_ref(), &query, &settings.sidebar));
            if unchanged {
                None
            } else {
                let rows = project_folded(&self.entries.borrow(), &settings.sidebar, source.as_ref(), &query);
                self.projection_stamp.replace(Some(ProjectionStamp::new(
                    generation, source, query.clone(), &settings.sidebar,
                )));
                Some(rows)
            }
        };
        let was_browsing = self.projected_query.borrow().is_empty();
        let browsing = query.is_empty();
        if was_browsing && !browsing {
            self.remember_current();
            self.pending_scroll.set(None);
        } else if !was_browsing && browsing {
            self.pending_scroll.set(Some(self.recall_current().unwrap_or_default().into()));
        } else if browsing && self.pending_scroll.get().is_none()
            && next.as_ref().is_some_and(|next| self.projected.borrow().as_slice() != next.as_slice())
        {
            self.prepare_geometry_restore();
        }
        self.projected_query.replace(query);
        let label = tr(if self.search.text().trim().is_empty() { "No playlists yet" } else { "No results" });
        if self.empty.label().as_str() != label.as_str() {
            self.empty.set_label(&label);
        }
        let row_count = next.as_ref().map_or_else(|| self.projected.borrow().len(), Vec::len);
        self.empty.set_visible(self.loaded.get() && row_count == 0);
        let minimum = browse_min_height(row_count);
        if self.scroller.min_content_height() != minimum {
            self.scroller.set_min_content_height(minimum);
        }
        self.scroll_owner.set_visible(row_count != 0);
        // Still update status and pending selection/scroll even on a cache
        // hit (e.g. empty catalog finished loading or same-source profile switch).
        let active = shell.navigation.routes.borrow().current().clone();
        if next.is_none() && self.pending_scroll.get().is_none() {
            self.select_route(&active);
            return;
        }
        // Preserve unchanged prefix/suffix widgets and the scroller itself.
        let mut previous = self.projected.borrow_mut();
        let selected_occurrence = previous.get(self.selection.selected() as usize)
            .map(|row| (row.entry.item, row.parent, row.route()));
        if let Some(next) = next
            && *previous != next
        {
            self.last_viewport.set(None);
            // An outstanding native index may refer to the old projection.
            if let Some(mut pending) = self.pending_scroll.get() {
                pending.requested = false;
                self.pending_scroll.set(Some(pending));
            }
            let prefix = previous.iter().zip(&next).take_while(|(a,b)| a == b).count();
            let suffix = previous[prefix..].iter().rev().zip(next[prefix..].iter().rev())
                .take_while(|(a,b)| a == b).count();
            let end = next.len() - suffix;
            let additions = next[prefix..end].iter().cloned()
                .map(glib::BoxedAnyObject::new).collect::<Vec<_>>();
            self.store.splice(prefix as u32, (previous.len()-prefix-suffix) as u32, &additions);
            *previous = next;
        }
        let restored = browsing.then(|| self.pending_scroll.get()).flatten()
            .and_then(|pending| pending.saved.selected)
            .and_then(|occurrence| occurrence.position(&previous))
            .filter(|index| previous[*index as usize].route().as_ref() == Some(&active))
            .map(|index| index as usize);
        let retained = restored.or_else(|| selected_occurrence.and_then(|(item, parent, route)| {
            if route.as_ref() != Some(&active) { return None; }
            previous.iter().position(|row| row.entry.item == item && row.parent == parent)
        }));
        drop(previous);
        if let Some(index) = retained {
            if self.selection.selected() != index as u32 {
                self.selection.set_selected(index as u32);
            }
        } else {
            self.select_route(&active);
        }
        if browsing && self.pending_scroll.get().is_some() {
            self.scroll_owner.queue_allocate();
        }
    }

    fn append_order_actions(
        &self, shell: &Rc<Shell>, occurrence: &TreeRow, surface: &ContextMenuSurface,
    ) {
        if !Self::enabled(shell) || !self.search.text().trim().is_empty() { return; }
        let source = source_id(shell);
        let Some(parent) = parent_id(&self.entries.borrow(), occurrence.parent) else { return };
        let id = order_id(&occurrence.entry);
        let rows = self.projected.borrow();
        let siblings = rows.iter().filter(|row| row.parent == occurrence.parent).collect::<Vec<_>>();
        let Some(index) = siblings.iter().position(|row| order_id(&row.entry) == id) else { return };
        let count = siblings.len();
        let custom = shell.settings.current.borrow().sidebar.playlist_tree_orders.iter().any(|group|
            group.source_id == source && group.parent_id == parent);
        for (label, icon, enabled, change) in [
            (msgid("Move up"), "rufin-go-up-symbolic", index > 0, OrderChange::Up),
            (msgid("Move down"), "rufin-go-down-symbolic", index + 1 < count, OrderChange::Down),
            (msgid("Move to top"), "rufin-go-up-symbolic", index > 0, OrderChange::First),
            (msgid("Move to bottom"), "rufin-go-down-symbolic", index + 1 < count, OrderChange::Last),
            (msgid("Restore alphabetical order"), "rufin-view-refresh-symbolic", custom, OrderChange::Reset),
        ] {
            let weak = Rc::downgrade(shell);
            let source = source.clone();
            let parent_key = occurrence.parent;
            let id = id.clone();
            surface.append_fixed_action_enabled(label, icon, enabled, move || {
                let Some(shell) = weak.upgrade() else { return };
                let tree = &shell.navigation_view.playlist_tree;
                if source_id(&shell) != source || !Self::enabled(&shell)
                    || !tree.search.text().trim().is_empty() { return; }
                // Re-evaluate against current settings and catalog, not stale menu positions.
                let entries = tree.entries.borrow().clone();
                let Some(parent) = parent_id(&entries, parent_key) else { return };
                let _ = shell.settings.update_app_settings("playlist tree order", |settings| {
                    let rows = project(&entries, &settings.sidebar, source.as_ref(), "");
                    let mut ids = rows.iter().filter(|row| row.parent == parent_key)
                        .map(|row| order_id(&row.entry)).collect::<Vec<_>>();
                    if !ids.contains(&id) { return false; }
                    if matches!(change, OrderChange::Reset) {
                        return settings.sidebar.reset_playlist_tree_order(source.as_ref(), parent.as_deref());
                    }
                    if !move_sibling(&mut ids, &id, change) { return false; }
                    settings.sidebar.set_playlist_tree_order(source.clone(), parent, ids)
                });
                tree.render(&shell);
            });
        }
    }

    pub(super) fn select_route(&self, route: &Route) {
        if !matches!(route, Route::PlaylistDetail(_) | Route::SmartPlaylistDetail(_)
            | Route::PlaylistFolder { smart: false, .. })
        {
            if self.selection.selected() != gtk::INVALID_LIST_POSITION {
                self.selection.set_selected(gtk::INVALID_LIST_POSITION);
            }
            return;
        }
        let rows = self.projected.borrow();
        if rows.get(self.selection.selected() as usize).and_then(TreeRow::route).as_ref() == Some(route) {
            return;
        }
        let position = rows.iter().position(|row| row.route().as_ref() == Some(route));
        let position = position.map_or(gtk::INVALID_LIST_POSITION, |index| index as u32);
        if self.selection.selected() != position {
            self.selection.set_selected(position);
        }
    }
}

impl Shell {
    // Reuse the native Windows minimize/restore transition, including cases
    // where the window is minimized without GTK emitting an unmap.
    pub(crate) fn prepare_sidebar_navigation_restore(&self) {
        self.navigation_view.playlist_tree.prepare_geometry_restore();
    }

    pub(crate) fn resume_sidebar_navigation_restore(&self) {
        let tree = &self.navigation_view.playlist_tree;
        if tree.pending_scroll.get().is_some() && tree.root.is_visible() {
            tree.scroll_owner.queue_allocate();
        }
    }
}

pub(super) fn toggle(shell: &Rc<Shell>) {
    if shell.settings.update_app_settings("playlist tree expansion", |settings| {
        settings.sidebar.playlist_tree_expanded = !settings.sidebar.playlist_tree_expanded;
        true
    }).is_some() {
        shell.rebuild_sidebar_navigation();
    }
}

fn tree_row(shell: &Rc<Shell>, row: TreeRow) -> gtk::Box {
    let root = gtk::Box::new(gtk::Orientation::Horizontal, 5);
    root.set_margin_start(4 + (row.depth.min(8) as i32) * 16);
    root.set_margin_end(4);
    let (icon, folder) = match row.entry.item {
        Item::PlaylistFolder(key) => ("rufin-folders-symbolic", Some(key)),
        Item::Smart(_) => ("rufin-smart-playlists-symbolic", None),
        _ => ("rufin-playlists-symbolic", None),
    };
    root.append(&gtk::Image::from_icon_name(icon));
    let label = gtk::Label::new(Some(&row.entry.name));
    label.set_xalign(0.0);
    label.set_hexpand(true);
    label.set_width_chars(1);
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    root.append(&label);
    root.set_tooltip_text(Some(&row.entry.name));
    if folder.is_some() {
        let description = if row.expanded { tr("Collapse folder") } else { tr("Expand folder") };
        let button = gtk::Button::builder()
            .icon_name(if row.expanded { "rufin-pan-down-symbolic" } else { "rufin-go-next-symbolic" })
            .tooltip_text(&description).css_classes(["flat"]).build();
        button.set_sensitive(!row.filtering);
        button.update_property(&[gtk::accessible::Property::Label(&description)]);
        let weak = Rc::downgrade(shell);
        let id = row.entry.object_id.clone();
        button.connect_clicked(move |_| {
            if let Some(shell) = weak.upgrade() {
                let _ = shell.settings.update_app_settings("playlist folder expansion", |settings| {
                    let expanded = !settings.sidebar.expanded_playlist_folders.contains(&id);
                    settings.sidebar.set_playlist_folder_expanded(&id, expanded)
                });
                shell.navigation_view.playlist_tree.render(&shell);
            }
        });
        root.append(&button);
    }
    let item = row.entry.item;
    let parent = row.parent;
    let occurrence = row.clone();
    let weak = Rc::downgrade(shell);
    let open = Rc::new(move |target: &gtk::Widget, position| {
        let Some(shell) = weak.upgrade() else { return };
        let scope = shell.products.source.selected_library().map(|selected| selected.source_key);
        let catalog = shell.products.library.clone();
        let task = shell.products.runtime.spawn(async move {
            catalog.rows_of(&[item], true, &library::ReadCancellation::new()).await
        });
        let occurrence = occurrence.clone();
        let target = target.downgrade();
        let weak = Rc::downgrade(&shell);
        glib::spawn_future_local(async move {
            let Some(row) = task.await.ok().and_then(Result::ok).and_then(|mut rows| rows.pop()) else { return };
            let (Some(shell), Some(target)) = (weak.upgrade(), target.upgrade()) else { return };
            if target.is_mapped() && PlaylistTree::enabled(&shell)
                && shell.products.source.selected_library().map(|selected| selected.source_key) == scope
            {
                crate::menus::media_menus::present_sidebar_playlist_tree_menu(
                    &target, &shell, row, parent, position, |surface| {
                        shell.navigation_view.playlist_tree.append_order_actions(&shell, &occurrence, surface);
                    },
                );
            }
        });
    });
    crate::widgets::interactions::install_context_menu_openers(&root, open);

    if let Some(route) = row.route().filter(|_| folder.is_none()) {
        let title = row.entry.name.clone();
        crate::widgets::media_drag::install_media_drag_source(&root, move || Some((
            MediaDragSource::playlist_occurrence(PlayTarget::Route(route.clone()), parent), title.clone()
        )));
    }
    if folder.is_some() || row.entry.writable {
        let drop = gtk::DropTarget::new(glib::BoxedAnyObject::static_type(), gtk::gdk::DragAction::COPY);
        drop.set_preload(true);
        drop.connect_notify_local(Some("value"), move |drop, _| {
            let Some(value) = drop.value() else { return };
            let accepts = media_drag_source(&value).is_some_and(|source| {
                let collection = crate::menus::playlist_folders::folder_takes_drag(&source);
                if folder.is_some() {
                    collection
                } else if let Item::Playlist(key) = item {
                    !collection && !source.is_same_playlist(key)
                } else {
                    false
                }
            });
            if !accepts {
                drop.reject();
            }
        });
        crate::widgets::media_drag::style_order_drop_target(&drop, false, |_| false);
        let weak = Rc::downgrade(shell);
        let name = row.entry.name;
        drop.connect_drop(move |drop, value, _, _| {
            if let Some(widget) = drop.widget() {
                crate::widgets::media_drag::clear_widget_drop_feedback(&widget);
            }
            let (Some(shell), Some(source)) = (weak.upgrade(), media_drag_source(value)) else { return false };
            if !PlaylistTree::enabled(&shell) { return false; }
            if let Some(key) = folder {
                crate::menus::playlist_folders::drop_playlists(&shell, Ok(key), source)
            } else if let Item::Playlist(key) = item {
                if crate::menus::playlist_folders::folder_takes_drag(&source) { return false; }
                crate::menus::media_menus::add_drag_to_playlist(&shell, key, name.clone(), source)
            } else { false }
        });
        root.add_controller(drop);
    }
    root
}

#[cfg(test)]
mod tests {
    use super::*;
    fn project_default(entries: &[SidebarPlaylistEntry], opened: &[String], query: &str) -> Vec<TreeRow> {
        let settings = SidebarSettings { expanded_playlist_folders: opened.to_vec(), ..Default::default() };
        project(entries, &settings, None, query)
    }
    fn entry(item: Item, id: &str, folders: Vec<PlaylistFolderKey>) -> SidebarPlaylistEntry {
        SidebarPlaylistEntry { item, object_id: id.into(), name: id.into(), folders, writable: false }
    }
    #[test]
    fn freequency_sidebar_playlist_tree_memberships_search_and_collapsed_folders() {
        let a = PlaylistFolderKey::from_raw(1);
        let b = PlaylistFolderKey::from_raw(2);
        let mix = Item::Playlist(library::PlaylistKey::from_raw(3));
        let smart = Item::Smart(library::SmartPlaylistKey::from_raw(4));
        let entries = vec![entry(Item::PlaylistFolder(a), "A", vec![]),
            entry(Item::PlaylistFolder(b), "B", vec![]), entry(mix,"Mix",vec![a,b]),
            entry(smart,"Smart",vec![b])];
        assert_eq!(project_default(&entries,&[], "").len(), 2);
        assert_eq!(project_default(&entries,&["B".into()], "").len(), 4);
        let found = project_default(&entries,&[], "mix");
        assert_eq!(found.iter().filter(|row| row.entry.item == mix).count(), 2);
        assert!(!found.iter().any(|row| row.entry.item == smart));
        assert_eq!(project_default(&entries,&[], "missing").len(), 0);
    }
    #[test]
    fn freequency_sidebar_nested_playlist_tree_projects_ancestors_and_depth() {
        let a = PlaylistFolderKey::from_raw(1);
        let b = PlaylistFolderKey::from_raw(2);
        let leaf = Item::Playlist(library::PlaylistKey::from_raw(3));
        let entries = vec![entry(Item::PlaylistFolder(a), "Parent", vec![]),
            entry(Item::PlaylistFolder(b), "Child", vec![a]), entry(leaf, "Mix", vec![b])];
        assert_eq!(project_default(&entries, &[], "").len(), 1);
        let opened = project_default(&entries, &["Parent".into()], "");
        assert_eq!(opened.len(), 2);
        assert_eq!(opened[1].depth, 1);
        let found = project_default(&entries, &[], "mix");
        assert_eq!(found.iter().map(|row| row.depth).collect::<Vec<_>>(), vec![0,1,2]);
        assert_eq!(found.last().unwrap().entry.item, leaf);
    }
    #[test]
    fn freequency_sidebar_playlist_tree_projects_500_without_rows_for_closed_folders() {
        let folder = PlaylistFolderKey::from_raw(1);
        let mut entries = vec![entry(Item::PlaylistFolder(folder), "Folder", vec![])];
        for i in 1..=500 {
            entries.push(entry(Item::Playlist(library::PlaylistKey::from_raw(i)),
                &format!("Playlist {i}"), vec![folder]));
        }
        assert_eq!(project_default(&entries, &[], "").len(), 1);
        assert_eq!(project_default(&entries, &["Folder".into()], "").len(), 501);
    }
    #[test]
    fn freequency_sidebar_tree_order_is_per_source_per_occurrence_and_filter_safe() {
        let a = PlaylistFolderKey::from_raw(1);
        let b = PlaylistFolderKey::from_raw(2);
        let entries = vec![
            entry(Item::PlaylistFolder(a), "A", vec![]),
            entry(Item::PlaylistFolder(b), "B", vec![]),
            entry(Item::Playlist(library::PlaylistKey::from_raw(3)), "Mix", vec![a,b]),
            entry(Item::Smart(library::SmartPlaylistKey::from_raw(4)), "Smart", vec![a,b]),
            entry(Item::Playlist(library::PlaylistKey::from_raw(5)), "Root", vec![]),
        ];
        let source = SourceId::new("source-a");
        let other = SourceId::new("source-b");
        let mut settings = SidebarSettings {
            expanded_playlist_folders: vec!["A".into(), "B".into()],
            ..Default::default()
        };
        assert!(settings.set_playlist_tree_order(Some(source.clone()), None,
            vec!["playlist:Root".into(), "folder:B".into(), "folder:A".into()]));
        assert!(settings.set_playlist_tree_order(Some(source.clone()), Some("B".into()),
            vec!["smart:Smart".into(), "playlist:Mix".into()]));
        let ordered = project(&entries, &settings, Some(&source), "");
        let names = ordered.iter().map(|row| row.entry.name.as_str()).collect::<Vec<_>>();
        assert_eq!(names, vec!["Root", "B", "Smart", "Mix", "A", "Mix", "Smart"]);
        let default = project(&entries, &settings, Some(&other), "");
        assert_eq!(default.iter().map(|row| row.entry.name.as_str()).collect::<Vec<_>>(),
            vec!["A","Mix","Smart","B","Mix","Smart","Root"]);
        let filtered = project(&entries, &settings, Some(&source), "mix");
        assert_eq!(filtered.iter().map(|row| row.entry.name.as_str()).collect::<Vec<_>>(),
            vec!["B","Mix","A","Mix"]);
        assert_eq!(project(&entries, &settings, Some(&source), ""), ordered);
    }

    #[test]
    fn freequency_sidebar_tree_move_boundaries_and_identity() {
        let mut ids = vec!["a".into(), "b".into(), "c".into()];
        assert!(!move_sibling(&mut ids, "a", OrderChange::Up));
        assert!(!move_sibling(&mut ids, "c", OrderChange::Down));
        assert!(!move_sibling(&mut ids, "missing", OrderChange::First));
        assert!(move_sibling(&mut ids, "b", OrderChange::Last));
        assert_eq!(ids, vec!["a","c","b"]);
        assert!(move_sibling(&mut ids, "b", OrderChange::First));
        assert_eq!(ids, vec!["b","a","c"]);
    }

    #[test]
    fn freequency_sidebar_overflow_minimum_is_bounded_not_a_maximum() {
        assert_eq!(browse_min_height(0), 0);
        assert_eq!(browse_min_height(1), BROWSE_ROW_MIN_HEIGHT);
        for rows in [2, 5, 50, 500, usize::MAX] {
            assert_eq!(browse_min_height(rows), 2 * BROWSE_ROW_MIN_HEIGHT);
        }
    }

    #[test]
    fn freequency_sidebar_overflow_restored_offset_clamps_to_native_range() {
        use super::super::route_position::clamp_route_position;
        assert_eq!(clamp_route_position(180.0, 0.0, 500.0, 100.0), 180.0);
        assert_eq!(clamp_route_position(180.0, 0.0, 500.0, 450.0), 50.0);
        assert_eq!(clamp_route_position(180.0, 0.0, 500.0, 500.0), 0.0);
    }

    #[test]
    fn freequency_panel_memory_playlist_contexts_are_independent_and_bounded() {
        let a = ViewportKey { source: Some(SourceKey::from_raw(1)), profile: ActiveLayoutProfile::Default };
        let narrow = ViewportKey { profile: ActiveLayoutProfile::Narrow, ..a };
        let other = ViewportKey { source: Some(SourceKey::from_raw(2)), ..a };
        let all = ViewportKey { source: None, ..a };
        let mut memory = ViewportMemory::default();
        for (key, value) in [(a, 20.0), (narrow, 80.0), (other, 120.0), (all, 180.0)] {
            memory.remember(key, Viewport { value, ..Default::default() });
        }
        assert_eq!(memory.recall(a).unwrap().value, 20.0);
        assert_eq!(memory.recall(narrow).unwrap().value, 80.0);
        assert_eq!(memory.recall(other).unwrap().value, 120.0);
        assert_eq!(memory.recall(all).unwrap().value, 180.0);
        for id in 10..10 + VIEWPORT_MEMORY_CAPACITY as i64 - 1 {
            memory.remember(ViewportKey { source: Some(SourceKey::from_raw(id)), ..a },
                Viewport::default());
        }
        // Touch the most recent surviving context, then insert one more.
        assert_eq!(memory.recall(all).unwrap().value, 180.0);
        assert!(memory.recall(a).is_none());
        memory.remember(a, Viewport { value: 42.0, ..Default::default() });
        assert_eq!(memory.0.len(), VIEWPORT_MEMORY_CAPACITY);
        assert_eq!(memory.recall(a).unwrap().value, 42.0);
    }

    #[test]
    fn freequency_panel_memory_playlist_occurrence_survives_order_but_not_removal() {
        let a = PlaylistFolderKey::from_raw(1);
        let b = PlaylistFolderKey::from_raw(2);
        let playlist = Item::Playlist(library::PlaylistKey::from_raw(3));
        let entries = vec![entry(Item::PlaylistFolder(a), "A", vec![]),
            entry(Item::PlaylistFolder(b), "B", vec![]),
            entry(playlist, "Mix", vec![a,b])];
        let mut settings = SidebarSettings {
            expanded_playlist_folders: vec!["A".into(), "B".into()],
            ..Default::default()
        };
        let rows = project(&entries, &settings, None, "");
        let anchor = Occurrence::of(&rows[3]);
        assert_eq!(anchor.parent, Some(b));
        assert_eq!(anchor.position(&rows), Some(3));
        assert!(settings.set_playlist_tree_order(None, None, vec!["folder:B".into(), "folder:A".into()]));
        let reordered = project(&entries, &settings, None, "");
        assert_eq!(anchor.position(&reordered), Some(1));
        settings.expanded_playlist_folders = vec!["A".into()];
        let collapsed = project(&entries, &settings, None, "");
        assert_eq!(anchor.position(&collapsed), None);
        assert!(collapsed.iter().any(|row| row.entry.item == playlist));
    }

    #[test]
    fn freequency_sidebar_projection_stamp_rebuilds_only_for_relevant_inputs() {
        let source = SourceId::new("local-a");
        let other = SourceId::new("local-b");
        let mut settings = SidebarSettings::default();
        let stamp = ProjectionStamp::new(1, Some(source.clone()), String::new(), &settings);
        assert!(stamp.matches(1, Some(&source), "", &settings));
        settings.pins_visible = !settings.pins_visible;
        assert!(stamp.matches(1, Some(&source), "", &settings));
        assert!(settings.set_playlist_tree_order(Some(other.clone()), None,
            vec!["playlist:1".into(), "playlist:2".into()]));
        assert!(stamp.matches(1, Some(&source), "", &settings));
        assert!(!stamp.matches(1, Some(&other), "", &settings));
        assert!(!stamp.matches(2, Some(&source), "", &settings));
        assert!(!stamp.matches(1, Some(&source), "mix", &settings));
        settings.expanded_playlist_folders.push("folder-a".into());
        assert!(!stamp.matches(1, Some(&source), "", &settings));
        let search = ProjectionStamp::new(1, Some(source.clone()), "mix".into(), &settings);
        settings.expanded_playlist_folders.clear();
        assert!(search.matches(1, Some(&source), "mix", &settings));
        assert!(settings.set_playlist_tree_order(Some(source.clone()), None,
            vec!["playlist:2".into(), "playlist:1".into()]));
        assert!(!search.matches(1, Some(&source), "mix", &settings));
    }

    #[test]
    fn freequency_sidebar_projection_catalog_equality_preserves_significant_edits() {
        let folder = PlaylistFolderKey::from_raw(1);
        let playlist = Item::Playlist(library::PlaylistKey::from_raw(2));
        let first = vec![entry(Item::PlaylistFolder(folder), "Folder", vec![]),
            entry(playlist, "Mix", vec![folder])];
        let mut reversed = first.iter().rev().cloned().collect::<Vec<_>>();
        assert!(same_catalog_entries(&first, &reversed));
        reversed[0].name = "Renamed".into();
        assert!(!same_catalog_entries(&first, &reversed));
        reversed[0].name = "Mix".into();
        reversed[0].writable = true;
        assert!(!same_catalog_entries(&first, &reversed));
        reversed[0].writable = false;
        reversed[0].folders.clear();
        assert!(!same_catalog_entries(&first, &reversed));
        assert!(!same_catalog_entries(&first, &first[..1]));
        let duplicate = vec![first[0].clone(), first[0].clone()];
        assert!(!same_catalog_entries(&first, &duplicate));
    }

    #[test]
    fn freequency_sidebar_projection_closed_folders_search_and_custom_order() {
        let folder = PlaylistFolderKey::from_raw(1);
        let a = Item::Playlist(library::PlaylistKey::from_raw(2));
        let b = Item::Playlist(library::PlaylistKey::from_raw(3));
        let root = Item::Smart(library::SmartPlaylistKey::from_raw(4));
        let entries = vec![entry(Item::PlaylistFolder(folder), "Álbuns", vec![]),
            entry(a, "ÁC", vec![folder]), entry(b, "AB", vec![folder]),
            entry(root, "Root", vec![])];
        let mut settings = SidebarSettings::default();
        assert!(settings.set_playlist_tree_order(None, Some("Álbuns".into()),
            vec!["playlist:ÁC".into(), "playlist:AB".into()]));
        let items = |query: &str, settings: &SidebarSettings| project(&entries, settings, None, query)
            .iter().map(|row| row.entry.item).collect::<Vec<_>>();
        assert_eq!(items("", &settings), vec![Item::PlaylistFolder(folder), root]);
        assert_eq!(items("  ALBUNS ", &settings), vec![Item::PlaylistFolder(folder), a, b]);
        assert_eq!(items("AB", &settings), vec![Item::PlaylistFolder(folder), b]);
        settings.expanded_playlist_folders.push("Álbuns".into());
        assert_eq!(items("", &settings), vec![Item::PlaylistFolder(folder), a, b, root]);
    }

}
