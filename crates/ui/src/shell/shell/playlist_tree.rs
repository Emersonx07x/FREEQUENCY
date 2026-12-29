//! Inline navigation over the resident playlist catalog. Only row names and
//! memberships are read until a user opens a page or context menu.
use std::{cell::{Cell, RefCell}, collections::HashMap, rc::Rc};

use adw::prelude::*;
use gtk::{gio, glib};
use library::{Item, PlaylistFolderKey, SidebarPlaylistEntry, SourceKey};
use localization::tr;
use rufin_core::{route::Route, settings::SidebarRouteItem};
use crate::widgets::{media_drag::{MediaDragSource, media_drag_source}, selection::PlayTarget};
use super::{Shell, layout::ResolvedLeftSidebarMode};

#[derive(Clone, Debug, Eq, PartialEq)]
struct TreeRow {
    entry: SidebarPlaylistEntry,
    parent: Option<PlaylistFolderKey>,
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

fn project(entries: &[SidebarPlaylistEntry], opened: &[String], query: &str) -> Vec<TreeRow> {
    let query = names::folded(query.trim());
    let matches = |entry: &SidebarPlaylistEntry| {
        query.is_empty() || names::folded(&entry.name).contains(query.as_str())
    };
    let mut folders = Vec::new();
    let mut roots = Vec::new();
    let mut members: HashMap<PlaylistFolderKey, Vec<&SidebarPlaylistEntry>> = HashMap::new();
    for entry in entries {
        if matches!(entry.item, Item::PlaylistFolder(_)) {
            folders.push(entry);
        } else if entry.folders.is_empty() {
            roots.push(entry);
        } else {
            for key in &entry.folders {
                members.entry(*key).or_default().push(entry);
            }
        }
    }
    let order = |rows: &mut Vec<&SidebarPlaylistEntry>| {
        rows.sort_by_cached_key(|entry| (names::folded(&entry.name), entry.object_id.clone()));
    };
    order(&mut folders);
    order(&mut roots);
    let mut rows = Vec::new();
    for folder in folders {
        let Item::PlaylistFolder(key) = folder.item else { continue };
        let mut children = members.remove(&key).unwrap_or_default();
        order(&mut children);
        let own_match = matches(folder);
        if !own_match && !children.iter().any(|entry| matches(entry)) {
            continue;
        }
        let expanded = !query.is_empty() || opened.contains(&folder.object_id);
        rows.push(TreeRow { entry: folder.clone(), parent: None, expanded, filtering: !query.is_empty() });
        if expanded {
            rows.extend(children.into_iter().filter(|entry| own_match || matches(entry))
                .map(|entry| TreeRow { entry: entry.clone(), parent: Some(key), expanded: false, filtering: false }));
        }
    }
    rows.extend(roots.into_iter().filter(|entry| matches(entry))
        .map(|entry| TreeRow { entry: entry.clone(), parent: None, expanded: false, filtering: false }));
    rows
}

/// One model and one virtualized view, retained while the sidebar is collapsed.
pub(super) struct PlaylistTree {
    pub(super) root: gtk::Box,
    search: gtk::SearchEntry,
    list: gtk::ListView,
    empty: gtk::Label,
    loaded: Cell<bool>,
    store: gio::ListStore,
    selection: gtk::SingleSelection,
    entries: RefCell<Vec<SidebarPlaylistEntry>>,
    projected: RefCell<Vec<TreeRow>>,
    scope: Cell<Option<Option<SourceKey>>>,
    revision: Cell<u64>,
    dirty: Cell<bool>,
    reading: Cell<bool>,
}

impl PlaylistTree {
    pub(super) fn new() -> Self {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 3);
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
        // CP29 replaces this bounded baseline with the adaptive space budget.
        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vscrollbar_policy(gtk::PolicyType::Automatic)
            .propagate_natural_height(true)
            .max_content_height(224)
            .vexpand(false)
            .child(&list)
            .build();
        root.append(&scroller);
        let empty = gtk::Label::new(None);
        empty.add_css_class("dim-label");
        empty.set_visible(false);
        root.append(&empty);
        Self { root, search, list, empty, loaded: Cell::new(false), store, selection, entries: RefCell::default(),
            projected: RefCell::default(), scope: Cell::new(None), revision: Cell::new(0),
            dirty: Cell::new(true), reading: Cell::new(false) }
    }

    pub(super) fn install(shell: &Rc<Shell>) {
        let tree = &shell.navigation_view.playlist_tree;
        let factory = gtk::SignalListItemFactory::new();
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
    }

    fn enabled(shell: &Shell) -> bool {
        let settings = shell.settings.current.borrow();
        settings.sidebar.playlist_tree_expanded
            && settings.sidebar.route_items.iter().any(|entry| entry.visible && entry.item == SidebarRouteItem::Playlists)
            && shell.left_sidebar_mode() == ResolvedLeftSidebarMode::Full
    }

    pub(super) fn sync(shell: &Rc<Shell>) {
        let tree = &shell.navigation_view.playlist_tree;
        let enabled = Self::enabled(shell);
        tree.root.set_visible(enabled);
        if !enabled {
            return;
        }
        let scope = shell.products.source.selected_library().map(|selected| selected.source_key);
        if tree.scope.replace(Some(scope)) != Some(scope) {
            tree.loaded.set(false);
            tree.entries.borrow_mut().clear();
            tree.invalidate();
        }
        tree.render(shell);
        Self::read_if_needed(shell);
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
                    tree.entries.replace(entries);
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
        let next = project(&self.entries.borrow(),
            &shell.settings.current.borrow().sidebar.expanded_playlist_folders,
            self.search.text().as_str());
        self.empty.set_label(&tr(if self.search.text().trim().is_empty() { "No playlists yet" } else { "No results" }));
        self.empty.set_visible(self.loaded.get() && next.is_empty());
        // Preserve unchanged prefix/suffix widgets and the scroller itself.
        let mut previous = self.projected.borrow_mut();
        if *previous != next {
            let prefix = previous.iter().zip(&next).take_while(|(a,b)| a == b).count();
            let suffix = previous[prefix..].iter().rev().zip(next[prefix..].iter().rev())
                .take_while(|(a,b)| a == b).count();
            let end = next.len() - suffix;
            let additions = next[prefix..end].iter().cloned()
                .map(glib::BoxedAnyObject::new).collect::<Vec<_>>();
            self.store.splice(prefix as u32, (previous.len()-prefix-suffix) as u32, &additions);
            *previous = next;
        }
        drop(previous);
        self.select_route(shell.navigation.routes.borrow().current());
    }

    pub(super) fn select_route(&self, route: &Route) {
        let rows = self.projected.borrow();
        if rows.get(self.selection.selected() as usize).and_then(TreeRow::route).as_ref() == Some(route) {
            return;
        }
        let position = rows.iter().position(|row| row.route().as_ref() == Some(route));
        self.selection.set_selected(position.map_or(gtk::INVALID_LIST_POSITION, |index| index as u32));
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
    root.set_margin_start(if row.parent.is_some() { 20 } else { 4 });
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
    let weak = Rc::downgrade(shell);
    let open = Rc::new(move |target: &gtk::Widget, position| {
        let Some(shell) = weak.upgrade() else { return };
        let scope = shell.products.source.selected_library().map(|selected| selected.source_key);
        let catalog = shell.products.library.clone();
        let task = shell.products.runtime.spawn(async move {
            catalog.rows_of(&[item], true, &library::ReadCancellation::new()).await
        });
        let target = target.downgrade();
        let weak = Rc::downgrade(&shell);
        glib::spawn_future_local(async move {
            let Some(row) = task.await.ok().and_then(Result::ok).and_then(|mut rows| rows.pop()) else { return };
            let (Some(shell), Some(target)) = (weak.upgrade(), target.upgrade()) else { return };
            if target.is_mapped() && PlaylistTree::enabled(&shell)
                && shell.products.source.selected_library().map(|selected| selected.source_key) == scope
            {
                crate::menus::media_menus::present_sidebar_playlist_tree_menu(&target, &shell, row, parent, position);
            }
        });
    });
    crate::widgets::interactions::install_context_menu_openers(&root, open);

    if let Some(route) = row.route().filter(|_| folder.is_none()) {
        let title = row.entry.name.clone();
        crate::widgets::media_drag::install_media_drag_source(&root, move || Some((
            MediaDragSource::capture_target(PlayTarget::Route(route.clone())), title.clone()
        )));
    }
    if folder.is_some() || row.entry.writable {
        let drop = gtk::DropTarget::new(glib::BoxedAnyObject::static_type(), gtk::gdk::DragAction::COPY);
        let weak = Rc::downgrade(shell);
        let name = row.entry.name;
        drop.connect_drop(move |_, value, _, _| {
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
        assert_eq!(project(&entries,&[], "").len(), 2);
        assert_eq!(project(&entries,&["B".into()], "").len(), 4);
        let found = project(&entries,&[], "mix");
        assert_eq!(found.iter().filter(|row| row.entry.item == mix).count(), 2);
        assert!(!found.iter().any(|row| row.entry.item == smart));
        assert_eq!(project(&entries,&[], "missing").len(), 0);
    }
    #[test]
    fn freequency_sidebar_playlist_tree_projects_500_without_rows_for_closed_folders() {
        let folder = PlaylistFolderKey::from_raw(1);
        let mut entries = vec![entry(Item::PlaylistFolder(folder), "Folder", vec![])];
        for i in 1..=500 {
            entries.push(entry(Item::Playlist(library::PlaylistKey::from_raw(i)),
                &format!("Playlist {i}"), vec![folder]));
        }
        assert_eq!(project(&entries, &[], "").len(), 1);
        assert_eq!(project(&entries, &["Folder".into()], "").len(), 501);
    }
}
