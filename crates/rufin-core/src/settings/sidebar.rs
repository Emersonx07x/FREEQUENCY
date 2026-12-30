use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use sources::SourceId;

fn default_true() -> bool {
    true
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(uniffi::Enum))]
pub enum SidebarRouteItem {
    Home,
    Search,
    Favorites,
    Albums,
    Tracks,
    Artists,
    AlbumArtists,
    Genres,
    Moods,
    Folders,
    Playlists,
    SmartPlaylists,
    History,
    Radio,
    NowPlaying,
}
impl SidebarRouteItem {
    pub fn from_stable_id(stable_id: &str) -> Option<Self> {
        serde_json::from_value(serde_json::Value::String(stable_id.to_owned())).ok()
    }

    /// Desktop sidebar entries, including the independent Now Playing action.
    pub fn all() -> [Self; 15] {
        [
            Self::Home,
            Self::Search,
            Self::Favorites,
            Self::Albums,
            Self::Tracks,
            Self::Artists,
            Self::AlbumArtists,
            Self::Genres,
            Self::Moods,
            Self::Radio,
            Self::History,
            Self::Folders,
            Self::Playlists,
            Self::SmartPlaylists,
            Self::NowPlaying,
        ]
    }

    pub fn is_library_route(self) -> bool {
        self != Self::NowPlaying
    }

    pub fn library_routes() -> impl Iterator<Item = Self> {
        Self::all().into_iter().filter(|item| item.is_library_route())
    }

    fn default_visible(self) -> bool {
        !matches!(self, Self::Search | Self::Moods | Self::Home | Self::AlbumArtists | Self::SmartPlaylists)
    }
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(uniffi::Record))]
pub struct SidebarRouteItemSettings {
    pub item: SidebarRouteItem,
    pub visible: bool,
}
pub use library::SidebarPin;

/// A custom navigation order, scoped to a selected library and sibling group.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SidebarPlaylistOrder {
    pub source_id: Option<SourceId>,
    pub parent_id: Option<String>,
    pub entries: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SidebarSettings {
    #[serde(default = "default_sidebar_route_items")]
    pub route_items: Vec<SidebarRouteItemSettings>,
    /// A boundary belongs to the route after it; legacy profiles have no boundaries.
    #[serde(default)]
    pub route_separators_before: Vec<SidebarRouteItem>,
    #[serde(default = "default_true")]
    pub route_separators_visible: bool,
    /// Inline playlists are opt-in; folder IDs survive source and catalog refreshes.
    #[serde(default)]
    pub playlist_tree_expanded: bool,
    #[serde(default)]
    pub expanded_playlist_folders: Vec<String>,
    #[serde(default)]
    pub playlist_tree_orders: Vec<SidebarPlaylistOrder>,
    #[serde(default = "default_true")]
    pub pins_visible: bool,
    #[serde(default)]
    pub pins: Vec<SidebarPin>,
    #[serde(default)]
    pub playlist_pin_imported_sources: Vec<SourceId>,
    #[serde(default = "default_true")]
    pub server_visible: bool,
}
impl Default for SidebarSettings {
    fn default() -> Self {
        Self {
            route_items: default_sidebar_route_items(),
            route_separators_before: vec![
                SidebarRouteItem::Favorites,
                SidebarRouteItem::Radio,
                SidebarRouteItem::History,
            ],
            route_separators_visible: true,
            playlist_tree_expanded: false,
            expanded_playlist_folders: Vec::new(),
            playlist_tree_orders: Vec::new(),
            pins_visible: true,
            pins: Vec::new(),
            playlist_pin_imported_sources: Vec::new(),
            server_visible: true,
        }
    }
}
impl SidebarSettings {
    pub fn pins_use_activity(&self) -> bool {
        self.pins_visible
            && self.pins.iter().any(|pin| {
                matches!(
                    pin,
                    SidebarPin::SmartPlaylist { .. }
                        | SidebarPin::PlaylistFolder { smart: true, .. }
                )
            })
    }

    pub fn pins_show_stations(&self) -> bool {
        self.pins_visible
            && self
                .pins
                .iter()
                .any(|pin| matches!(pin, SidebarPin::Station { .. }))
    }

    /// Partition visible routes without empty or repeated visual boundaries. A hidden
    /// anchor carries its boundary to the next visible route; leading/trailing gaps vanish.
    pub fn visible_route_groups(&self) -> Vec<Vec<&SidebarRouteItemSettings>> {
        let mut groups: Vec<Vec<&SidebarRouteItemSettings>> = Vec::new();
        let mut boundary = false;
        for entry in &self.route_items {
            boundary |= self.route_separators_visible
                && self.route_separators_before.contains(&entry.item);
            if !entry.visible {
                continue;
            }
            if groups.is_empty() || boundary {
                groups.push(Vec::new());
            }
            groups.last_mut().expect("a group was created").push(entry);
            boundary = false;
        }
        groups
    }

    pub fn set_playlist_folder_expanded(&mut self, id: &str, expanded: bool) -> bool {
        if id.is_empty() || self.expanded_playlist_folders.iter().any(|stored| stored == id) == expanded {
            return false;
        }
        if expanded {
            self.expanded_playlist_folders.push(id.to_owned());
        } else {
            self.expanded_playlist_folders.retain(|stored| stored != id);
        }
        true
    }

    /// Store the visible sibling order without discarding temporarily absent entries.
    /// Ordering is a navigation preference, not a playlist/folder mutation.
    pub fn set_playlist_tree_order(
        &mut self,
        source_id: Option<SourceId>,
        parent_id: Option<String>,
        visible: Vec<String>,
    ) -> bool {
        let mut seen = HashSet::new();
        if visible.is_empty() || visible.iter().any(|id| id.is_empty() || !seen.insert(id)) {
            return false;
        }
        let existing = self.playlist_tree_orders.iter_mut().find(|group|
            group.source_id == source_id && group.parent_id == parent_id);
        if let Some(group) = existing {
            // Replace visible slots; retain absent siblings at their existing positions.
            let mut next = visible.iter().cloned();
            let mut merged = Vec::new();
            for id in &group.entries {
                if seen.contains(id) {
                    if let Some(replacement) = next.next() {
                        merged.push(replacement);
                    }
                } else {
                    merged.push(id.clone());
                }
            }
            merged.extend(next);
            if group.entries == merged {
                return false;
            }
            group.entries = merged;
        } else {
            self.playlist_tree_orders.push(SidebarPlaylistOrder {
                source_id, parent_id, entries: visible,
            });
        }
        true
    }

    pub fn reset_playlist_tree_order(
        &mut self,
        source_id: Option<&SourceId>,
        parent_id: Option<&str>,
    ) -> bool {
        let before = self.playlist_tree_orders.len();
        self.playlist_tree_orders.retain(|group|
            group.source_id.as_ref() != source_id || group.parent_id.as_deref() != parent_id);
        before != self.playlist_tree_orders.len()
    }

    pub fn set_route_separator_before(&mut self, item: SidebarRouteItem, present: bool) -> bool {
        if !self.route_items.iter().any(|entry| entry.item == item)
            || self.route_separators_before.contains(&item) == present
        {
            return false;
        }
        if present {
            self.route_separators_before.push(item);
        } else {
            self.route_separators_before.retain(|anchor| *anchor != item);
        }
        true
    }

    pub fn set_route_visible(&mut self, item: SidebarRouteItem, visible: bool) -> bool {
        let Some(stored) = self
            .route_items
            .iter_mut()
            .find(|stored| stored.item == item)
        else {
            return false;
        };
        if stored.visible == visible {
            return false;
        }
        stored.visible = visible;
        self.sanitize();
        true
    }

    pub fn move_route(&mut self, item: SidebarRouteItem, delta: isize) -> bool {
        let Some(index) = self.route_items.iter().position(|entry| entry.item == item) else {
            return false;
        };
        let new_index = if delta < 0 {
            index.saturating_sub(1)
        } else {
            (index + 1).min(self.route_items.len().saturating_sub(1))
        };
        if index == new_index {
            return false;
        }
        self.route_items.swap(index, new_index);
        self.sanitize();
        true
    }

    /// Clients without desktop-only actions move across library entries only.
    pub(crate) fn move_library_route(&mut self, item: SidebarRouteItem, delta: isize) -> bool {
        if !item.is_library_route() {
            return false;
        }
        let Some(index) = self.route_items.iter().position(|entry| entry.item == item) else {
            return false;
        };
        let next = if delta < 0 {
            self.route_items[..index]
                .iter()
                .rposition(|entry| entry.item.is_library_route())
        } else {
            self.route_items[index + 1..]
                .iter()
                .position(|entry| entry.item.is_library_route())
                .map(|offset| index + 1 + offset)
        };
        let Some(next) = next else {
            return false;
        };
        self.route_items.swap(index, next);
        self.sanitize();
        true
    }

    pub fn reorder_route(
        &mut self,
        source: SidebarRouteItem,
        target: SidebarRouteItem,
        after: bool,
    ) -> bool {
        if source == target {
            return false;
        }
        let before = self.route_items.clone();
        let Some(source_index) = self
            .route_items
            .iter()
            .position(|entry| entry.item == source)
        else {
            return false;
        };
        let entry = self.route_items.remove(source_index);
        let Some(mut target_index) = self
            .route_items
            .iter()
            .position(|entry| entry.item == target)
        else {
            self.route_items
                .insert(source_index.min(self.route_items.len()), entry);
            return false;
        };
        if after {
            target_index += 1;
        }
        self.route_items
            .insert(target_index.min(self.route_items.len()), entry);
        let changed = self.route_items != before;
        if changed {
            self.sanitize();
        }
        changed
    }

    pub fn sanitize(&mut self) {
        let mut sanitized = Vec::with_capacity(SidebarRouteItem::all().len());
        for entry in &self.route_items {
            if !SidebarRouteItem::all().contains(&entry.item)
                || sanitized
                    .iter()
                    .any(|existing: &SidebarRouteItemSettings| existing.item == entry.item)
            {
                continue;
            }
            sanitized.push(entry.clone());
        }
        for item in SidebarRouteItem::all() {
            if !sanitized.iter().any(|entry| entry.item == item) {
                insert_sidebar_route_item_in_default_order(
                    &mut sanitized,
                    SidebarRouteItemSettings {
                        item,
                        visible: item.default_visible(),
                    },
                );
            }
        }
        if !sanitized
            .iter()
            .any(|entry| entry.visible && entry.item.is_library_route())
            && let Some(home) = sanitized
                .iter_mut()
                .find(|entry| entry.item == SidebarRouteItem::Home)
        {
            home.visible = true;
        }
        self.route_items = sanitized;
        let mut seen_folders = HashSet::new();
        self.expanded_playlist_folders
            .retain(|id| !id.is_empty() && seen_folders.insert(id.clone()));
        let mut seen_order_groups = HashSet::new();
        self.playlist_tree_orders.retain_mut(|group| {
            let mut seen = HashSet::new();
            group.entries.retain(|id| !id.is_empty() && seen.insert(id.clone()));
            !group.entries.is_empty()
                && group.parent_id.as_ref().is_none_or(|id| !id.is_empty())
                && group.source_id.as_ref().is_none_or(|id| !id.as_str().is_empty())
                && seen_order_groups.insert((group.source_id.clone(), group.parent_id.clone()))
        });
        let mut seen_boundaries = HashSet::new();
        self.route_separators_before
            .retain(|anchor| seen_boundaries.insert(*anchor));
        // A Rufin playlist belongs to no source, whatever source a release saved its pin with.
        for pin in &mut self.pins {
            if let SidebarPin::Playlist {
                source_id,
                playlist_id,
            } = pin
                && playlist_id.starts_with("rufin:playlist:")
            {
                *source_id = None;
            }
        }
        let mut seen = HashSet::new();
        self.pins.retain(|pin| seen.insert(pin.clone()));
        let mut seen = HashSet::new();
        self.playlist_pin_imported_sources
            .retain(|source| seen.insert(source.clone()));
    }

    pub fn is_pinned(&self, pin: &SidebarPin) -> bool {
        self.pins.contains(pin)
    }

    /// Pins of one source's items name them under another source that took its items.
    pub(crate) fn move_source(&mut self, from: &SourceId, into: &SourceId) {
        let mut pins = Vec::with_capacity(self.pins.len());
        for mut pin in std::mem::take(&mut self.pins) {
            match &mut pin {
                SidebarPin::Album { source_id, .. }
                | SidebarPin::Artist { source_id, .. }
                | SidebarPin::Genre { source_id, .. } => {
                    if source_id == from {
                        *source_id = into.clone();
                    }
                }
                SidebarPin::Playlist { source_id, .. } | SidebarPin::Station { source_id, .. } => {
                    if source_id.as_ref() == Some(from) {
                        *source_id = Some(into.clone());
                    }
                }
                SidebarPin::View { page, .. } => {
                    if let Ok(mut list) = serde_json::from_str::<crate::saved::SavedList>(page)
                        && &list.source_id == from
                    {
                        list.source_id = into.clone();
                        *page = serde_json::to_string(&list).unwrap_or_default();
                    }
                }
                SidebarPin::SmartPlaylist { .. } | SidebarPin::PlaylistFolder { .. } => {}
            }
            if !pins.contains(&pin) {
                pins.push(pin);
            }
        }
        self.pins = pins;
        let mut moved_orders = Vec::new();
        self.playlist_tree_orders.retain(|group| {
            if group.source_id.as_ref() == Some(from) {
                moved_orders.push(group.clone());
                false
            } else {
                true
            }
        });
        for mut group in moved_orders {
            group.source_id = Some(into.clone());
            if let Some(existing) = self.playlist_tree_orders.iter_mut().find(|existing|
                existing.source_id == group.source_id && existing.parent_id == group.parent_id
            ) {
                let mut seen = existing.entries.iter().cloned().collect::<HashSet<_>>();
                existing.entries.extend(group.entries.into_iter().filter(|id| seen.insert(id.clone())));
            } else {
                self.playlist_tree_orders.push(group);
            }
        }
        let imported = self.playlist_pin_imported_sources.contains(from);
        self.playlist_pin_imported_sources
            .retain(|source| source != from);
        if imported && !self.playlist_pin_imported_sources.contains(into) {
            self.playlist_pin_imported_sources.push(into.clone());
        }
    }

    pub fn set_pinned(&mut self, pin: SidebarPin, pinned: bool) -> bool {
        if pinned {
            if crate::saved::SavedList::of_pin(&pin)
                .is_some_and(|list| list.is_physical_folder() && list.matching_folder_pin(&self.pins).is_some())
            {
                return false;
            }
            if self.pins.contains(&pin) {
                return false;
            }
            self.pins.push(pin);
            return true;
        }
        let previous_len = self.pins.len();
        self.pins.retain(|stored| stored != &pin);
        self.pins.len() != previous_len
    }

    /// Keeps a saved list: in the place of the one it replaces, the pin with its id, else
    /// first.
    pub fn save_view(&mut self, saved: SidebarPin) -> bool {
        let SidebarPin::View { id, .. } = &saved else {
            return false;
        };
        let kept = self
            .pins
            .iter()
            .position(|pin| matches!(pin, SidebarPin::View { id: kept, .. } if kept == id));
        match kept {
            Some(index) if self.pins[index] == saved => false,
            Some(index) => {
                self.pins[index] = saved;
                true
            }
            None => {
                self.pins.insert(0, saved);
                true
            }
        }
    }

    /// Pins `pin` first, where the sidebar's drop area for new pins stands.
    pub fn pin_first(&mut self, pin: SidebarPin) -> bool {
        if self.pins.contains(&pin) {
            return false;
        }
        self.pins.insert(0, pin);
        true
    }

    pub fn reorder_pin(&mut self, moved: &SidebarPin, target: &SidebarPin, after: bool) -> bool {
        if moved == target {
            return false;
        }
        let Some(moved_index) = self.pins.iter().position(|pin| pin == moved) else {
            return false;
        };
        let mut reordered = self.pins.clone();
        let moved = reordered.remove(moved_index);
        let Some(target_index) = reordered.iter().position(|pin| pin == target) else {
            return false;
        };
        reordered.insert(target_index + usize::from(after), moved);
        if reordered == self.pins {
            return false;
        }
        self.pins = reordered;
        true
    }

    pub fn pin_drop_after(&self, moved: &SidebarPin, target: &SidebarPin) -> Option<bool> {
        let moved_index = self.pins.iter().position(|pin| pin == moved)?;
        let target_index = self.pins.iter().position(|pin| pin == target)?;
        (moved_index != target_index).then_some(moved_index < target_index)
    }
    pub fn import_playlist_pins_once(
        &mut self,
        source_id: SourceId,
        playlist_ids: impl IntoIterator<Item = String>,
    ) -> bool {
        if self.playlist_pin_imported_sources.contains(&source_id) {
            return false;
        }
        for playlist_id in playlist_ids {
            self.set_pinned(
                SidebarPin::Playlist {
                    source_id: Some(source_id.clone()),
                    playlist_id,
                },
                true,
            );
        }
        self.playlist_pin_imported_sources.push(source_id);
        true
    }
}
fn insert_sidebar_route_item_in_default_order(
    items: &mut Vec<SidebarRouteItemSettings>,
    entry: SidebarRouteItemSettings,
) {
    // Keep the historical insertion order when repairing older saved profiles.
    // In particular a missing desktop action must not reorder existing entries.
    let default_order = SidebarRouteItem::all();
    let Some(entry_index) = default_order.iter().position(|item| *item == entry.item) else {
        items.push(entry);
        return;
    };
    let insert_index = items
        .iter()
        .position(|existing| {
            default_order
                .iter()
                .position(|item| *item == existing.item)
                .is_some_and(|existing_index| existing_index > entry_index)
        })
        .unwrap_or(items.len());
    items.insert(insert_index, entry);
}
fn default_sidebar_route_items() -> Vec<SidebarRouteItemSettings> {
    use SidebarRouteItem::*;
    [
        NowPlaying, Favorites, Artists, Albums, Tracks, Genres, Radio, Playlists,
        History, Folders, Home, Search, AlbumArtists, Moods, SmartPlaylists,
    ]
        .into_iter()
        .map(|item| SidebarRouteItemSettings {
            item,
            visible: item.default_visible(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_defaults_and_sanitization_preserve_saved_behavior() {
        let defaults = SidebarSettings::default();
        assert_eq!(
            defaults
                .route_items
                .iter()
                .map(|entry| entry.item)
                .collect::<Vec<_>>(),
            [SidebarRouteItem::NowPlaying, SidebarRouteItem::Favorites, SidebarRouteItem::Artists,
                SidebarRouteItem::Albums, SidebarRouteItem::Tracks, SidebarRouteItem::Genres,
                SidebarRouteItem::Radio, SidebarRouteItem::Playlists, SidebarRouteItem::History,
                SidebarRouteItem::Folders, SidebarRouteItem::Home, SidebarRouteItem::Search,
                SidebarRouteItem::AlbumArtists, SidebarRouteItem::Moods, SidebarRouteItem::SmartPlaylists]
        );
        assert_eq!(
            defaults
                .route_items
                .iter()
                .filter(|entry| !entry.visible)
                .map(|entry| entry.item)
                .collect::<Vec<_>>(),
            [SidebarRouteItem::Home, SidebarRouteItem::Search, SidebarRouteItem::AlbumArtists,
                SidebarRouteItem::Moods, SidebarRouteItem::SmartPlaylists]
        );

        let mut saved = defaults.clone();
        saved.route_items.rotate_left(4);
        saved.route_items[0].visible = false;
        let expected = saved.route_items.clone();
        saved.sanitize();
        assert_eq!(saved.route_items, expected);
    }

    #[test]
    fn freequency_sidebar_now_playing_migrates_and_persists_order_and_visibility() {
        let mut settings = SidebarSettings::default();
        settings.route_items = SidebarRouteItem::all().into_iter()
            .filter(|item| *item != SidebarRouteItem::NowPlaying)
            .map(|item| SidebarRouteItemSettings { item, visible: true }).collect();
        settings.route_items.rotate_left(4);
        settings.route_items[0].visible = false;
        let legacy = settings.route_items.clone();
        settings.sanitize();
        assert_eq!(&settings.route_items[..legacy.len()], legacy.as_slice());
        assert_eq!(settings.route_items.last().unwrap().item, SidebarRouteItem::NowPlaying);
        assert!(settings.route_items.last().unwrap().visible);
        assert!(settings.move_route(SidebarRouteItem::NowPlaying, -1));
        assert!(settings.reorder_route(SidebarRouteItem::NowPlaying, legacy[0].item, false));
        assert!(settings.set_route_visible(SidebarRouteItem::NowPlaying, false));
        let mut restored: SidebarSettings = serde_json::from_str(
            &serde_json::to_string(&settings).unwrap(),
        ).unwrap();
        restored.sanitize();
        assert_eq!(restored, settings);
        assert_eq!(restored.route_items[0].item, SidebarRouteItem::NowPlaying);
        assert!(!restored.route_items[0].visible);
        assert!(restored.set_route_visible(SidebarRouteItem::NowPlaying, true));
        for entry in &mut restored.route_items {
            if entry.item.is_library_route() {
                entry.visible = false;
            }
        }
        restored.sanitize();
        assert!(restored.route_items.iter().any(|entry|
            entry.item == SidebarRouteItem::Home && entry.visible));
    }

    #[test]
    fn freequency_sidebar_library_clients_skip_desktop_action_when_moving() {
        let mut settings = SidebarSettings::default();
        // Historical custom order with a desktop-only action inserted between library routes.
        settings.route_items = SidebarRouteItem::all().into_iter()
            .map(|item| SidebarRouteItemSettings { item, visible: true }).collect();
        assert!(settings.reorder_route(SidebarRouteItem::NowPlaying, SidebarRouteItem::Home, true));
        assert!(settings.move_library_route(SidebarRouteItem::Search, -1));
        assert_eq!(settings.route_items[0].item, SidebarRouteItem::Search);
        assert_eq!(settings.route_items[1].item, SidebarRouteItem::NowPlaying);
        assert_eq!(settings.route_items[2].item, SidebarRouteItem::Home);
        assert!(!settings.move_library_route(SidebarRouteItem::NowPlaying, -1));
    }

    #[test]
    fn freequency_sidebar_default_groups_and_reset_order() {
        use SidebarRouteItem::*;
        let mut settings = crate::settings::app::Settings::default();
        let groups = |sidebar: &SidebarSettings| sidebar.visible_route_groups().into_iter()
            .map(|group| group.into_iter().map(|entry| entry.item).collect::<Vec<_>>())
            .collect::<Vec<_>>();
        let expected = vec![
            vec![NowPlaying], vec![Favorites, Artists, Albums, Tracks, Genres],
            vec![Radio, Playlists], vec![History, Folders],
        ];
        assert_eq!(groups(&settings.sidebar), expected);
        settings.sidebar.set_route_separator_before(Albums, true);
        settings.sidebar.route_separators_visible = false;
        settings.sidebar.move_route(Radio, 1);
        settings.reset_section(crate::settings::SettingsSection::SidebarItems);
        assert_eq!(groups(&settings.sidebar), expected);
    }

    #[test]
    fn freequency_sidebar_legacy_separator_migration_and_roundtrip() {
        use SidebarRouteItem::*;
        let mut old = SidebarSettings::default();
        old.route_items.rotate_left(7);
        old.route_items[0].visible = false;
        let mut value = serde_json::to_value(&old).unwrap();
        value.as_object_mut().unwrap().remove("route_separators_before");
        value.as_object_mut().unwrap().remove("route_separators_visible");
        let mut restored: SidebarSettings = serde_json::from_value(value).unwrap();
        restored.sanitize();
        assert_eq!(restored.route_items, old.route_items);
        assert!(restored.route_separators_before.is_empty());
        assert!(restored.set_route_separator_before(Radio, true));
        assert!(!restored.set_route_separator_before(Radio, true));
        restored.route_separators_before.push(Radio);
        restored.sanitize();
        assert_eq!(restored.route_separators_before, vec![Radio]);
        restored.route_separators_visible = false;
        let mut decoded: SidebarSettings = serde_json::from_str(
            &serde_json::to_string(&restored).unwrap()).unwrap();
        decoded.sanitize();
        assert_eq!(restored, decoded);
        assert!(decoded.set_route_separator_before(Radio, false));
        assert!(decoded.route_separators_before.is_empty());
    }

    #[test]
    fn freequency_sidebar_tree_expansion_migrates_and_roundtrips() {
        let old = SidebarSettings::default();
        let mut value = serde_json::to_value(&old).unwrap();
        value.as_object_mut().unwrap().remove("playlist_tree_expanded");
        value.as_object_mut().unwrap().remove("expanded_playlist_folders");
        let mut restored: SidebarSettings = serde_json::from_value(value).unwrap();
        assert!(!restored.playlist_tree_expanded);
        assert!(restored.expanded_playlist_folders.is_empty());
        restored.playlist_tree_expanded = true;
        assert!(restored.set_playlist_folder_expanded("stable-folder", true));
        assert!(!restored.set_playlist_folder_expanded("stable-folder", true));
        restored.expanded_playlist_folders.push("stable-folder".into());
        restored.sanitize();
        assert_eq!(restored.expanded_playlist_folders, vec!["stable-folder"]);
        let decoded: SidebarSettings = serde_json::from_str(
            &serde_json::to_string(&restored).unwrap()
        ).unwrap();
        assert_eq!(decoded, restored);
        assert!(restored.set_playlist_folder_expanded("stable-folder", false));
        assert!(restored.expanded_playlist_folders.is_empty());
        assert_eq!(restored.route_items, old.route_items);
    }

    #[test]
    fn freequency_sidebar_tree_order_migration_roundtrip_and_scoped_reset() {
        let mut legacy = serde_json::to_value(SidebarSettings::default()).unwrap();
        legacy.as_object_mut().unwrap().remove("playlist_tree_orders");
        let mut settings: SidebarSettings = serde_json::from_value(legacy).unwrap();
        assert!(settings.playlist_tree_orders.is_empty());
        let a = SourceId::new("a");
        let b = SourceId::new("b");
        assert!(settings.set_playlist_tree_order(Some(a.clone()), None,
            vec!["a".into(), "absent".into(), "b".into()]));
        assert!(settings.set_playlist_tree_order(Some(a.clone()), None,
            vec!["b".into(), "a".into(), "new".into()]));
        assert_eq!(settings.playlist_tree_orders[0].entries, vec!["b","absent","a","new"]);
        assert!(settings.set_playlist_tree_order(Some(b.clone()), None, vec!["other".into()]));
        assert!(settings.set_playlist_tree_order(Some(a.clone()), Some("folder".into()), vec!["a".into()]));
        assert!(!settings.set_playlist_tree_order(Some(a.clone()), None, vec!["a".into(),"a".into()]));
        let encoded = serde_json::to_string(&settings).unwrap();
        let mut restored: SidebarSettings = serde_json::from_str(&encoded).unwrap();
        restored.sanitize();
        assert_eq!(restored, settings);
        assert!(restored.reset_playlist_tree_order(Some(&a), None));
        assert_eq!(restored.playlist_tree_orders.len(), 2);
        assert!(!restored.reset_playlist_tree_order(Some(&a), None));
    }

    #[test]
    fn freequency_sidebar_tree_order_sanitize_and_source_merge() {
        let a = SourceId::new("a");
        let b = SourceId::new("b");
        let mut settings = SidebarSettings::default();
        assert!(settings.set_playlist_tree_order(Some(a.clone()), None, vec!["x".into(),"y".into()]));
        assert!(settings.set_playlist_tree_order(Some(b.clone()), None, vec!["y".into(),"z".into()]));
        settings.playlist_tree_orders[0].entries.extend(["x".into(), "".into()]);
        settings.playlist_tree_orders.push(settings.playlist_tree_orders[0].clone());
        settings.sanitize();
        assert_eq!(settings.playlist_tree_orders.len(), 2);
        assert_eq!(settings.playlist_tree_orders[0].entries, vec!["x","y"]);
        settings.move_source(&a, &b);
        assert_eq!(settings.playlist_tree_orders.len(), 1);
        assert_eq!(settings.playlist_tree_orders[0].source_id, Some(b));
        assert_eq!(settings.playlist_tree_orders[0].entries, vec!["y","z","x"]);
    }

    #[test]
    fn freequency_sidebar_hidden_anchors_and_reordering_never_create_empty_groups() {
        use SidebarRouteItem::*;
        let mut settings = SidebarSettings::default();
        settings.set_route_visible(NowPlaying, false);
        settings.set_route_visible(Radio, false);
        settings.set_route_separator_before(Playlists, true);
        settings.set_route_separator_before(SmartPlaylists, true);
        assert_eq!(settings.visible_route_groups().iter().map(Vec::len).collect::<Vec<_>>(),
            vec![5, 1, 2]);
        assert!(settings.reorder_route(Playlists, Artists, false));
        assert!(settings.visible_route_groups().iter().all(|group| !group.is_empty()));
        let flat = settings.visible_route_groups().into_iter().flatten()
            .map(|entry| entry.item).collect::<Vec<_>>();
        assert_eq!(flat, settings.route_items.iter().filter(|entry| entry.visible)
            .map(|entry| entry.item).collect::<Vec<_>>());
        settings.route_separators_visible = false;
        assert_eq!(settings.visible_route_groups().len(), 1);
    }

    fn pin(id: &str) -> SidebarPin {
        SidebarPin::Playlist {
            source_id: Some(SourceId::new("test:source")),
            playlist_id: id.to_string(),
        }
    }

    #[test]
    fn saved_pins_keep_cross_source_identity_and_global_order() {
        let first = SidebarPin::Genre {
            source_id: SourceId::new("first"),
            genre_id: "rock".into(),
        };
        let second = SidebarPin::Genre {
            source_id: SourceId::new("second"),
            genre_id: "rock".into(),
        };
        let global = SidebarPin::Playlist {
            source_id: None,
            playlist_id: "mix".into(),
        };
        let saved = serde_json::json!({
            "pins": [first, second, global, first],
            "playlist_pin_imported_sources": ["first", "second"]
        });
        let mut settings: SidebarSettings = serde_json::from_value(saved).unwrap();
        settings.sanitize();
        assert_eq!(
            settings.pins,
            [first.clone(), second.clone(), global.clone()]
        );
        assert!(settings.reorder_pin(&second, &global, true));
        assert_eq!(settings.pins, [first, global, second]);
        let encoded = serde_json::to_value(&settings).unwrap();
        assert_eq!(
            encoded["playlist_pin_imported_sources"],
            serde_json::json!(["first", "second"])
        );
        assert_eq!(
            serde_json::from_value::<SidebarSettings>(encoded).unwrap(),
            settings
        );
    }

    #[test]
    fn playlist_import_appends_globally_once_and_preserves_unpinning() {
        let first = SourceId::new("plex");
        let second = SourceId::new("emby");
        let mut settings = SidebarSettings::default();
        assert!(settings.import_playlist_pins_once(first.clone(), ["mix".into()]));
        assert!(settings.import_playlist_pins_once(second.clone(), ["mix".into()]));
        let removed = settings.pins[0].clone();
        let retained = settings.pins[1].clone();
        settings.set_pinned(removed, false);
        let mut restored: SidebarSettings =
            serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert!(!restored.import_playlist_pins_once(first, ["mix".into()]));
        assert!(!restored.import_playlist_pins_once(second, ["mix".into()]));
        assert_eq!(restored.pins, [retained]);
    }

    #[test]
    fn reorder_pin_places_relative_to_the_target_and_ignores_no_ops() {
        let first = pin("first");
        let second = pin("second");
        let third = pin("third");
        let mut settings = SidebarSettings {
            pins: vec![first.clone(), second.clone(), third.clone()],
            ..SidebarSettings::default()
        };

        assert!(settings.reorder_pin(&first, &second, true));
        assert_eq!(
            settings.pins,
            [second.clone(), first.clone(), third.clone()]
        );
        assert!(settings.reorder_pin(&third, &second, false));
        assert_eq!(settings.pins, [third, second.clone(), first]);
        assert!(!settings.reorder_pin(&second, &second, false));
    }

    #[test]
    fn pin_drop_direction_follows_the_existing_order() {
        let first = pin("first");
        let second = pin("second");
        let third = pin("third");
        let settings = SidebarSettings {
            pins: vec![first.clone(), second.clone(), third.clone()],
            ..SidebarSettings::default()
        };

        assert_eq!(settings.pin_drop_after(&first, &second), Some(true));
        assert_eq!(settings.pin_drop_after(&third, &second), Some(false));
        assert_eq!(settings.pin_drop_after(&second, &second), None);
        assert_eq!(settings.pin_drop_after(&pin("missing"), &second), None);
    }
}

/// The most items a Home block lists: what a source's own sections are synced to.
pub const MAX_HOME_BLOCK_ITEMS: u8 = 24;

/// Whether `block` has an item count and rows to choose: every block but the showcase, which
/// shows one album, and Quick mix, whose entries are its own.
const fn has_home_block_options(block: library::HomeBlockKind) -> bool {
    !matches!(
        block,
        library::HomeBlockKind::Showcase | library::HomeBlockKind::QuickMix
    )
}

/// How many items `block` lists until it is chosen: featured genres list half as many.
const fn home_block_items(block: library::HomeBlockKind) -> u8 {
    match block {
        library::HomeBlockKind::Genres => MAX_HOME_BLOCK_ITEMS / 2,
        _ => MAX_HOME_BLOCK_ITEMS,
    }
}
/// The most rows a Home block stacks in a column.
pub const MAX_HOME_BLOCK_ROWS: u8 = 3;

/// One Home block's own choices.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(uniffi::Record))]
pub struct HomeBlockOptions {
    pub block: library::HomeBlockKind,
    /// How many items it lists.
    #[serde(default = "default_home_block_items")]
    pub items: u8,
    /// The rows each of its columns stacks. Unset, tracks and genres stack two rows and
    /// albums and artists show as cards.
    #[serde(default)]
    pub rows: Option<u8>,
}

fn default_home_block_items() -> u8 {
    MAX_HOME_BLOCK_ITEMS
}

/// How Home shows its blocks.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
#[cfg_attr(feature = "bindings", derive(uniffi::Record))]
pub struct HomeSettings {
    pub size: super::layout::DisplaySize,
    pub spacing: super::layout::DisplaySpacing,
    /// The blocks whose choices differ from the defaults.
    pub blocks: Vec<HomeBlockOptions>,
}

impl HomeSettings {
    /// `block`'s choices; the defaults for the showcase and a server's own sections.
    pub fn block(&self, block: Option<library::HomeBlockKind>) -> HomeBlockOptions {
        let block = block.unwrap_or(library::HomeBlockKind::Showcase);
        self.blocks
            .iter()
            .find(|options| options.block == block)
            .cloned()
            .unwrap_or(HomeBlockOptions {
                block,
                items: home_block_items(block),
                rows: None,
            })
    }

    /// Changes `block`'s choices; false when it has none or they stay as they are.
    pub(crate) fn edit_block(
        &mut self,
        block: library::HomeBlockKind,
        edit: impl FnOnce(&mut HomeBlockOptions),
    ) -> bool {
        if !has_home_block_options(block) {
            return false;
        }
        let before = self.clone();
        let mut options = self.block(Some(block));
        edit(&mut options);
        self.blocks.retain(|options| options.block != block);
        self.blocks.push(options);
        self.sanitize();
        *self != before
    }

    pub(crate) fn sanitize(&mut self) {
        let mut seen = Vec::new();
        self.blocks.retain_mut(|options| {
            options.items = options.items.clamp(1, MAX_HOME_BLOCK_ITEMS);
            options.rows = options.rows.map(|rows| rows.clamp(1, MAX_HOME_BLOCK_ROWS));
            let kept = has_home_block_options(options.block)
                && !seen.contains(&options.block)
                && (options.items != home_block_items(options.block) || options.rows.is_some());
            seen.push(options.block);
            kept
        });
        self.blocks.sort_by_key(|options| {
            library::HomeBlockKind::all()
                .iter()
                .position(|block| *block == options.block)
        });
    }
}

/// A Home block as the block editor lists it.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "bindings", derive(uniffi::Record))]
pub struct HomeBlockRow {
    pub block: library::HomeBlockKind,
    /// Its title, untranslated.
    pub title: String,
    pub visible: bool,
    /// Whether it can be shown or hidden: the last visible block stays.
    pub can_toggle: bool,
    /// Whether it has an item count and rows to choose.
    pub has_options: bool,
    pub items: u8,
    /// What its item count resets to.
    pub default_items: u8,
    pub rows: Option<u8>,
}

/// The visible blocks in their order, then the hidden ones in their default order.
pub(crate) fn home_block_rows(
    visible: &[library::HomeBlockKind],
    home: &HomeSettings,
) -> Vec<HomeBlockRow> {
    shown_order(visible, &library::HomeBlockKind::all())
        .into_iter()
        .map(|block| {
            let shown = visible.contains(&block);
            let options = home.block(Some(block));
            HomeBlockRow {
                block,
                title: super::presentation::home_block_title(block).into(),
                visible: shown,
                can_toggle: !shown || visible.len() > 1,
                has_options: has_home_block_options(block),
                items: options.items,
                default_items: home_block_items(block),
                rows: options.rows,
            }
        })
        .collect()
}

/// The shown items of a list in their order, then the hidden ones in the order of `all`.
pub(crate) fn shown_order<T: Copy + PartialEq>(shown: &[T], all: &[T]) -> Vec<T> {
    let mut order = shown.to_vec();
    order.extend(all.iter().copied().filter(|item| !shown.contains(item)));
    order
}

/// Shows an item of a list where [`shown_order`] lists it, or hides it; hiding the last shown
/// item is refused.
pub(crate) fn set_shown<T: Copy + PartialEq>(
    shown: &mut Vec<T>,
    all: &[T],
    item: T,
    visible: bool,
) -> bool {
    if visible == shown.contains(&item) || (!visible && shown.len() <= 1) {
        return false;
    }
    if !visible {
        shown.retain(|listed| *listed != item);
        return true;
    }
    let order = shown_order(shown, all);
    let rank = |item: &T| order.iter().position(|ordered| ordered == item);
    let at = shown
        .iter()
        .position(|listed| rank(listed) > rank(&item))
        .unwrap_or(shown.len());
    shown.insert(at, item);
    true
}

/// Moves a shown item one place up (`delta` below zero) or down.
pub(crate) fn move_shown<T: PartialEq>(shown: &mut [T], item: T, delta: isize) -> bool {
    let Some(index) = shown.iter().position(|listed| *listed == item) else {
        return false;
    };
    let next = if delta < 0 {
        index.saturating_sub(1)
    } else {
        (index + 1).min(shown.len().saturating_sub(1))
    };
    shown.swap(index, next);
    index != next
}

/// Moves a shown item before or after another.
pub(crate) fn reorder_shown<T: Copy + PartialEq>(
    shown: &mut Vec<T>,
    source: T,
    target: T,
    after: bool,
) -> bool {
    if source == target || !shown.contains(&target) {
        return false;
    }
    let Some(index) = shown.iter().position(|listed| *listed == source) else {
        return false;
    };
    let before = shown.clone();
    let item = shown.remove(index);
    let target = shown
        .iter()
        .position(|listed| *listed == target)
        .map_or(shown.len(), |at| at + usize::from(after));
    shown.insert(target, item);
    *shown != before
}

/// A Search section as the section editor lists it.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "bindings", derive(uniffi::Record))]
pub struct SearchSectionRow {
    pub section: library::SearchSection,
    /// Its title, untranslated.
    pub title: String,
    pub visible: bool,
    /// Whether it can be shown or hidden: the last visible section stays.
    pub can_toggle: bool,
}

/// The visible sections in their order, then the hidden ones.
pub(crate) fn search_section_rows(shown: &[library::SearchSection]) -> Vec<SearchSectionRow> {
    shown_order(shown, &library::SearchSection::ALL)
        .into_iter()
        .map(|section| {
            let visible = shown.contains(&section);
            SearchSectionRow {
                section,
                title: super::presentation::search_section_title(section).into(),
                visible,
                can_toggle: !visible || shown.len() > 1,
            }
        })
        .collect()
}
