//! Saved lists: a library's list as it was filtered, kept under a name among the sidebar's
//! pins. The pin holds the name and the list, so both go where the pins go; the picture
//! chosen for it is a file in Rufin's data folder on this device, written when it is saved.

use std::path::PathBuf;

use library::{Collection, MemberRead, SidebarPin, SourceId};
use localization::{msgid, tr, trn_with};

use crate::filters::{FilterChip, ListFilters};
use crate::route::{CollectionCategory, Route};
use crate::source::SourceOwner;
use crate::view::OpenOptions;

/// The list a saved pin opens, in the library it was saved in.
#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[cfg_attr(feature = "bindings", derive(uniffi::Record))]
pub struct SavedList {
    pub source_id: SourceId,
    pub route: Route,
    pub category: CollectionCategory,
    pub filters: ListFilters,
    /// For a physical folder shortcut only: the exact selected music-folder scope.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder_scope: Option<String>,
}

/// What a saved pin shows.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "bindings", derive(uniffi::Record))]
pub struct SavedView {
    pub id: String,
    pub name: String,
    pub list: SavedList,
    pub chips: Vec<FilterChip>,
    /// The list's name and how many filters it has on.
    pub summary: String,
    /// When its picture was written, in unix seconds; none without one.
    pub picture: Option<u64>,
}

impl SavedList {
    /// The list a page on `route` of `source` is saved as: a root list with a filter on.
    pub fn of(source: Option<&SourceId>, route: &Route, options: &OpenOptions) -> Option<Self> {
        let source_id = source?.clone();
        let filters = options.filters.offered(route, options.category);
        (matches!(
            route,
            Route::Tracks | Route::Albums | Route::Artists | Route::AlbumArtists | Route::Favorites
        ) && !filters.is_empty())
        .then(|| Self {
            source_id,
            route: route.clone(),
            category: options.category,
            filters,
            folder_scope: None,
        })
    }

    /// A physical folder shortcut uses the existing saved-pin representation, not a
    /// second sidebar collection. Names may change; identity is exact path IDs and scope.
    pub fn physical_folder(selected: &crate::runtime::SelectedLibrary, route: &Route) -> Option<Self> {
        let Route::Folders { path } = route else { return None };
        if path.is_empty() || path.iter().any(|entry| entry.id.is_empty()) {
            return None;
        }
        Some(Self {
            source_id: selected.source_id.clone(),
            route: route.clone(),
            category: CollectionCategory::Tracks,
            filters: ListFilters::default(),
            folder_scope: selected.music_folder_object_id.clone(),
        })
    }

    pub fn is_physical_folder(&self) -> bool {
        matches!(self.route, Route::Folders { .. })
    }

    /// Physical paths are local to their source/root and must not be sent as shared pins.
    pub fn is_physical_folder_pin(pin: &SidebarPin) -> bool {
        Self::of_pin(pin).is_some_and(|list| list.is_physical_folder())
    }

    pub fn folder_scope_matches(&self, selected: Option<&crate::runtime::SelectedLibrary>) -> bool {
        selected.is_some_and(|selected| selected.source_id == self.source_id
            && selected.music_folder_object_id == self.folder_scope)
    }

    /// Return the existing pin even if its displayed path/name has subsequently changed.
    pub fn matching_folder_pin(&self, pins: &[SidebarPin]) -> Option<SidebarPin> {
        let Route::Folders { path } = &self.route else { return None };
        pins.iter().find(|pin| {
            let Some(list) = Self::of_pin(pin) else { return false };
            let Route::Folders { path: other } = &list.route else { return false };
            list.source_id == self.source_id && list.folder_scope == self.folder_scope
                && path.iter().map(|entry| &entry.id).eq(other.iter().map(|entry| &entry.id))
        }).cloned()
    }

    /// The list a pin keeps.
    pub fn of_pin(pin: &SidebarPin) -> Option<Self> {
        match pin {
            SidebarPin::View { page, .. } => serde_json::from_str(page).ok(),
            _ => None,
        }
    }

    /// What its page opens with.
    pub fn options(&self) -> OpenOptions {
        OpenOptions {
            category: self.category,
            filters: self.filters.clone(),
            ..OpenOptions::default()
        }
    }

    /// The pin that keeps the list as `name`: the one with `id` again, or a new one.
    pub fn pin(&self, id: Option<String>, name: String) -> SidebarPin {
        SidebarPin::View {
            id: id.unwrap_or_else(|| format!("{:016x}", crate::playback::random_u64())),
            name,
            page: serde_json::to_string(self).unwrap_or_default(),
        }
    }

    fn lists_tracks(&self) -> bool {
        self.route == Route::Tracks
            || self.route == Route::Favorites && self.category == CollectionCategory::Tracks
    }

    /// The name of the list, untranslated.
    pub fn title(&self) -> &'static str {
        match (&self.route, self.category) {
            (Route::Folders { .. }, _) => msgid("Folders"),
            (Route::Albums, _) => msgid("Albums"),
            (Route::Artists, _) => msgid("Artists"),
            (Route::AlbumArtists, _) => msgid("Album Artists"),
            (Route::Favorites, _) => msgid("Favorites"),
            _ => msgid("Tracks"),
        }
    }

    /// The tracks a picture for the list is made from: the ones it lists, or for albums and
    /// artists the library's tracks in its genres and years; with `here`, of those that play
    /// on this device.
    pub(crate) fn cover_read(
        &self,
        source: library::SourceKey,
        folder: Option<library::FolderKey>,
        here: bool,
    ) -> MemberRead {
        let kept = self.filters.read(&self.route, self.category, here);
        let mut read = MemberRead::new(Collection::Source(source));
        read.folder = folder;
        read.filters = if self.lists_tracks() {
            kept
        } else {
            library::Filters {
                here,
                genres: kept.genres,
                year_from: kept.year_from,
                year_to: kept.year_to,
                ..library::Filters::default()
            }
        }
        .into();
        read
    }
}

impl SourceOwner {
    /// Where a saved list's picture is kept. An id is the hex a pin was made with; one that
    /// came from elsewhere names no file.
    fn saved_picture_file(&self, id: &str) -> Option<PathBuf> {
        (!id.is_empty() && id.len() <= 32 && id.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .then(|| self.shared.saved_dir.join(id))
    }

    /// What a saved pin shows; none for a pin of another kind, one whose list cannot be read,
    /// or one of a library Rufin no longer has.
    pub fn saved_view(&self, pin: &SidebarPin) -> Option<SavedView> {
        let SidebarPin::View { id, name, .. } = pin else {
            return None;
        };
        let list = SavedList::of_pin(pin)?;
        self.shared.catalog.source_key(&list.source_id)?;
        let chips = list.filters.chips();
        let picture = self
            .saved_picture_file(id)
            .and_then(|file| std::fs::metadata(file).ok())
            .and_then(|file| file.modified().ok())
            .and_then(|written| written.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|written| written.as_secs());
        Some(SavedView {
            id: id.clone(),
            name: name.clone(),
            summary: if let Route::Folders { path } = &list.route {
                path.iter().map(|entry| entry.name.as_str()).collect::<Vec<_>>().join(" / ")
            } else { format!(
                "{} · {}",
                tr(list.title()),
                trn_with(
                    "{count} filter",
                    "{count} filters",
                    chips.len() as u64,
                    &[("count", &chips.len().to_string())],
                )
            ) },
            list,
            chips,
            picture,
        })
    }

    /// The picture kept for a saved list.
    pub fn saved_picture(&self, id: &str) -> Option<Vec<u8>> {
        std::fs::read(self.saved_picture_file(id)?).ok()
    }

    /// Drops the picture kept for a pin that is no longer among the pins; other pins keep none.
    pub fn forget_saved(&self, pin: &SidebarPin) {
        if let SidebarPin::View { id, .. } = pin
            && let Some(file) = self.saved_picture_file(id)
        {
            let _ = std::fs::remove_file(file);
        }
    }

    /// Keeps `change` as a saved list's picture: a square of it, or none.
    pub fn set_saved_picture(
        &self,
        id: &str,
        change: &sources::ArtworkChange,
    ) -> Result<(), String> {
        let file = self
            .saved_picture_file(id)
            .ok_or_else(|| "Invalid saved list".to_owned())?;
        match change {
            sources::ArtworkChange::Replace(image) => {
                let picture = artwork::square_thumbnail(&image.bytes, 512)
                    .map_err(|error| error.to_string())?;
                std::fs::create_dir_all(&self.shared.saved_dir)
                    .and_then(|()| std::fs::write(file, picture))
                    .map_err(|error| error.to_string())
            }
            sources::ArtworkChange::Remove => match std::fs::remove_file(file) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                    Err(error.to_string())
                }
                _ => Ok(()),
            },
        }
    }
}

#[cfg_attr(feature = "bindings", uniffi::export)]
impl SourceOwner {
    /// Selects the library `list` was saved in, unless it is the selected one: its list opens
    /// there.
    pub async fn select_saved(&self, list: SavedList) -> sources::SourceResult<()> {
        if list.is_physical_folder() {
            return if list.folder_scope_matches(self.selected_library().as_ref()) {
                Ok(())
            } else {
                Err(sources::SourceError::InvalidRequest("Select the original source and music folder"))
            };
        }
        if self
            .selected_library()
            .is_some_and(|selected| selected.source_id == list.source_id)
        {
            return Ok(());
        }
        self.select_source(list.source_id).await.map(drop)
    }
}

#[cfg(test)]
mod freequency_folder_shortcut_tests {
    use super::*;
    use crate::route::FolderPathItem;

    fn selected(scope: Option<&str>) -> crate::runtime::SelectedLibrary {
        crate::runtime::SelectedLibrary {
            source_id: SourceId::new("local"), source_key: library::SourceKey::from_raw(1),
            music_folder_key: None, music_folder_object_id: scope.map(str::to_owned),
            music_folders: std::sync::Arc::from([]), here_only: false,
        }
    }

    #[test]
    fn freequency_folder_shortcut_identity_is_exact_and_names_can_change() {
        let route = |name: &str| Route::Folders { path: vec![FolderPathItem {
            id: "folder-id".into(), name: name.into(),
        }] };
        let scope = selected(Some("root"));
        let list = SavedList::physical_folder(&scope, &route("Old")).unwrap();
        let pin = list.pin(Some("abc".into()), "Old".into());
        let renamed = SavedList::physical_folder(&scope, &route("New")).unwrap();
        assert_eq!(renamed.matching_folder_pin(&[pin.clone()]), Some(pin.clone()));
        assert!(renamed.folder_scope_matches(Some(&scope)));
        assert!(!renamed.folder_scope_matches(Some(&selected(None))));
        let other = SavedList::physical_folder(&selected(None), &route("New")).unwrap();
        assert!(other.matching_folder_pin(&[pin.clone()]).is_none());
        assert!(SavedList::is_physical_folder_pin(&pin));
        assert!(SavedList::physical_folder(&scope, &Route::Folders { path: vec![] }).is_none());
        let mut sidebar = crate::settings::SidebarSettings::default();
        assert!(sidebar.set_pinned(pin, true));
        assert!(!sidebar.set_pinned(renamed.pin(Some("def".into()), "New".into()), true));
    }

    #[test]
    fn freequency_folder_shortcut_legacy_saved_list_still_deserializes() {
        let original = SavedList { source_id: SourceId::new("local"), route: Route::Tracks,
            category: CollectionCategory::Tracks, filters: ListFilters::default(), folder_scope: None };
        let mut legacy = serde_json::to_value(original).unwrap();
        legacy.as_object_mut().unwrap().remove("folder_scope");
        let list: SavedList = serde_json::from_value(legacy).unwrap();
        assert!(!list.is_physical_folder());
        assert!(list.folder_scope.is_none());
    }
}
