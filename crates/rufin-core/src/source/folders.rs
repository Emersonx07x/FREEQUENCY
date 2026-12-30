use std::sync::Arc;

use crate::runtime::SelectedLibrary;
use crate::runtime::source::{ConfiguredSources, SourceOperation};
use crate::route::FolderPathItem;
use library::{FolderKey, LibraryError, LibraryResult, ReadCancellation};

#[derive(Clone)]
pub enum FolderProjection {
    Live {
        folders: Arc<[sources::LiveFolder]>,
        objects: Arc<[String]>,
        index: FolderIndex,
    },
    Cached(Option<FolderKey>),
}

/// Evidence about the folder itself, not about all of its tracks.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FolderIndex {
    Root,
    Indexed,
    NotIndexed,
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FolderStatus {
    Indexed,
    NotIndexed,
    Unknown,
    Refreshing,
    FolderUnavailable,
    SomeFoldersUnavailable,
    SourceUnavailable,
}

impl FolderProjection {
    pub fn index(&self) -> FolderIndex {
        match self {
            Self::Live { index, .. } => *index,
            Self::Cached(Some(_)) => FolderIndex::Indexed,
            Self::Cached(None) => FolderIndex::Root,
        }
    }

    /// The tracks it lists: the live folder's own, or the source's in [`Self::folder`].
    pub fn collection(&self, source: library::SourceKey) -> library::Collection {
        match self {
            Self::Live { objects, .. } => library::Collection::Objects {
                source,
                ids: Arc::clone(objects),
            },
            Self::Cached(_) => library::Collection::Source(source),
        }
    }

    /// A live projection lists direct members. A cached folder, however, can
    /// contain descendants; never silently broaden a direct-only play.
    pub(crate) fn direct_collection(&self, source: library::SourceKey) -> Option<library::Collection> {
        matches!(self, Self::Live { .. }).then(|| self.collection(source))
    }

    /// The cached folder whose tracks it lists.
    pub fn folder(&self) -> Option<FolderKey> {
        match self {
            Self::Live { .. } => None,
            Self::Cached(folder) => *folder,
        }
    }

    pub fn live_folders<'a>(
        &'a self,
        filter: &'a str,
        descending: bool,
    ) -> impl Iterator<Item = &'a sources::LiveFolder> {
        let folders = match self {
            Self::Live { folders, .. } => folders.as_ref(),
            Self::Cached(_) => &[],
        };
        let filter = names::folded(filter.trim());
        (0..folders.len())
            .map(move |index| {
                &folders[if descending {
                    folders.len() - 1 - index
                } else {
                    index
                }]
            })
            .filter(move |folder| names::folded(&folder.name).contains(&filter))
    }
}

pub async fn resolve_folder(
    owner: &super::SourceOwner,
    catalog: &library::Catalog,
    selected: &SelectedLibrary,
    folder_object_id: Option<&str>,
    cancellation: &ReadCancellation,
) -> LibraryResult<FolderProjection> {
    // File-backed path IDs may name another configured root. Check the selected
    // music folder before either the live read or the cached fallback. Opaque
    // server/plugin identifiers are not filesystem paths.
    if let (Some(root), Some(id)) = (selected.music_folder_object_id.as_deref(), folder_object_id) {
        let path_based = owner.configuration(&selected.source_id)
            .is_some_and(|source| source.is(|kind| matches!(kind,
                library::SourceKind::Local | library::SourceKind::Webdav | library::SourceKind::Smb)));
        if path_based && (root.contains("://") || std::path::Path::new(root).is_absolute())
            && !file_folder_within_scope(id, root)
        {
            return Err(LibraryError::InvalidRequest(
                localization::tr("Select the original source and music folder"),
            ));
        }
    }
    // While pages show only what plays here, the Store's folders list, which count downloads.
    if !selected.here_only {
        let live = async {
            let source = owner
                .cached_client(&selected.source_id)
                .ok_or(sources::SourceError::NotFound)?;
            source
                .browse_folder(
                    catalog,
                    folder_object_id,
                    selected.music_folder_object_id.as_deref(),
                )
                .await
        };
        let live = tokio::select! {
            result = live => result,
            () = cancellation.cancelled() => return Err(LibraryError::ReadCancelled),
        };
        // The live page lists what the source holds now; member reads show the resident tracks.
        match live {
            Ok(mut page) => {
                owner.tell_folders_apart(&mut page.folders);
                page.folders
                    .sort_by_cached_key(|folder| folder.name.to_lowercase());
                let index = match folder_object_id.or(selected.music_folder_object_id.as_deref()) {
                    None => FolderIndex::Root,
                    Some(path) => {
                        let is_file = owner.configuration(&selected.source_id)
                            .is_some_and(|source| source.is(library::SourceKind::file_library));
                        let result = if is_file {
                            catalog.file_folder_indexed(selected.source_key, path, cancellation).await
                        } else {
                            folder_key(catalog, selected.source_key, Some(path), cancellation)
                                .await.map(|key| key.is_some())
                        };
                        match result {
                            Ok(true) => FolderIndex::Indexed,
                            Ok(false) => FolderIndex::NotIndexed,
                            Err(LibraryError::ReadCancelled) => return Err(LibraryError::ReadCancelled),
                            Err(error) => {
                                tracing::debug!(%error, "folder index status unknown");
                                FolderIndex::Unknown
                            }
                        }
                    }
                };
                return Ok(FolderProjection::Live {
                    folders: page.folders.into(),
                    objects: page.tracks.into(),
                    index,
                });
            }
            Err(error) => {
                tracing::debug!(%error, "live Folder unavailable; using exact cached Folder");
            }
        }
    }
    let resolved = folder_key(catalog, selected.source_key, folder_object_id, cancellation).await?;
    exact_cached_folder_scope(
        folder_object_id.is_some(),
        resolved,
        selected.music_folder_key,
    )
    .map(FolderProjection::Cached)
}

// Match only a genuine ancestor (not "Music" against "Music2").
fn in_local_root(id: &str, root: &str) -> bool {
    if root.is_empty() { return false; }
    if id == root { return true; }
    if root.contains("://") {
        let root = root.trim_end_matches('/');
        return id.strip_prefix(root).is_some_and(|tail| tail.starts_with('/'));
    }
    let root = std::path::Path::new(root);
    root.is_absolute() && std::path::Path::new(id).starts_with(root)
}

// The catalog uses lexical path IDs. Do not canonicalize on disk or follow
// symlinks here; this guard also applies when the root is offline.
fn file_folder_within_scope(id: &str, root: &str) -> bool {
    if !in_local_root(id, root) { return false; }
    if root.contains("://") {
        return !id.split('/').any(|part| {
            let dots = part.to_ascii_lowercase().replace("%2e", ".");
            matches!(dots.as_str(), "." | "..")
        });
    }
    let path = std::path::Path::new(id);
    path.is_absolute() && !path.components().any(|part| part == std::path::Component::ParentDir)
}

/// Existing local inventory paths may open in the native file manager. Reject
/// arbitrary URLs, relative paths, traversal, other sources and unavailable roots.
pub fn local_folder_uri(
    selected: &SelectedLibrary,
    id: &str,
    configured: &ConfiguredSources,
) -> Option<String> {
    if configured.selected_source_id.as_ref() != Some(&selected.source_id)
        || !configured.sources.iter().any(|source| source.id == selected.source_id && source.kind == "local")
    {
        return None;
    }
    let path = std::path::Path::new(id);
    if !path.is_absolute() || path.components().any(|part| part == std::path::Component::ParentDir) {
        return None;
    }
    // A nested unavailable configured root wins over an available ancestor.
    let mut roots = configured.local_folders.iter().filter(|root| in_local_root(id, &root.root)).peekable();
    if roots.peek().is_none() || roots.any(|root| root.unavailable) {
        return None;
    }
    url::Url::from_directory_path(path).ok().map(String::from)
}

/// A row's cache key is evidence; a live row without a key is not evidence of absence.
pub fn row_folder_index(folder: &library::FolderRow) -> FolderIndex {
    if folder.folder_key.is_some() { FolderIndex::Indexed } else { FolderIndex::Unknown }
}

/// Derive presentation from existing source notices, without touching the
/// drive, inferring deletion, or initiating another scan.
pub fn folder_status(
    selected: &SelectedLibrary,
    path: &[FolderPathItem],
    index: FolderIndex,
    configured: &ConfiguredSources,
    operation: &SourceOperation,
) -> Option<FolderStatus> {
    if configured.selected_source_id.as_ref() != Some(&selected.source_id) {
        return None;
    }
    let source = configured.sources.iter().find(|source| source.id == selected.source_id)?;
    if source.kind == "local" {
        if configured.local_folders.iter().any(|root| root.unavailable
            && (path.iter().any(|item| in_local_root(&item.id, &root.root))
                || selected.music_folder_object_id.as_deref()
                    .is_some_and(|id| in_local_root(id, &root.root)))) {
            return Some(FolderStatus::FolderUnavailable);
        }
        if path.is_empty() && selected.music_folder_object_id.is_none()
            && configured.local_folders.iter().any(|root| root.unavailable)
        {
            return Some(if configured.local_folders.len() == 1 {
                FolderStatus::FolderUnavailable
            } else {
                FolderStatus::SomeFoldersUnavailable
            });
        }
    }
    if source.unreachable {
        return Some(FolderStatus::SourceUnavailable);
    }
    if matches!(operation, SourceOperation::Refreshing { source_id, .. } if source_id == &selected.source_id) {
        return Some(FolderStatus::Refreshing);
    }
    match index {
        FolderIndex::Root => None,
        FolderIndex::Indexed => Some(FolderStatus::Indexed),
        FolderIndex::NotIndexed => Some(FolderStatus::NotIndexed),
        FolderIndex::Unknown => Some(FolderStatus::Unknown),
    }
}

impl super::SourceOwner {
    /// Names the Local folders among `folders` that share a name by where they are, as the
    /// Folders page lists the library's folders side by side.
    pub(crate) fn tell_folders_apart(&self, folders: &mut [sources::LiveFolder]) {
        let local = self.list_sources().local_folders;
        let place = |folder: &sources::LiveFolder| {
            local
                .iter()
                .find(|local| local.root == folder.object_id)
                .map(|local| local.location.clone())
        };
        let shared = |folder: &sources::LiveFolder| {
            let name = names::folded(&folder.name);
            folders
                .iter()
                .filter(|other| names::folded(&other.name) == name)
                .count()
                > 1
        };
        let places = folders
            .iter()
            .map(|folder| shared(folder).then(|| place(folder)).flatten())
            .collect::<Vec<_>>();
        for (folder, place) in folders.iter_mut().zip(places) {
            if let Some(place) = place {
                folder.name = place;
            }
        }
    }
}

/// The key of a source's cached folder by object id: None for no folder, and while the Store
/// holds no such folder, where a source's pages and download rules read the whole source.
pub(crate) async fn folder_key(
    catalog: &library::Catalog,
    source: library::SourceKey,
    object_id: Option<&str>,
    cancellation: &ReadCancellation,
) -> LibraryResult<Option<FolderKey>> {
    let Some(object_id) = object_id else {
        return Ok(None);
    };
    Ok(catalog
        .catalog_keys(
            library::CatalogKind::Folder,
            Some(source),
            &[object_id.to_owned()],
            cancellation,
        )
        .await?
        .first()
        .map(|key| FolderKey::from_raw(*key)))
}

fn exact_cached_folder_scope(
    nested: bool,
    resolved: Option<FolderKey>,
    root_scope: Option<FolderKey>,
) -> LibraryResult<Option<FolderKey>> {
    if nested {
        resolved.map(Some).ok_or_else(|| {
            LibraryError::InvalidRequest("the exact cached Folder is unavailable".to_string())
        })
    } else {
        Ok(root_scope)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freequency_folder_playback_direct_members_exclude_children_and_cached_aggregates() {
        let source = library::SourceKey::from_raw(7);
        let projection = FolderProjection::Live {
            folders: vec![sources::LiveFolder { object_id: "child".into(), name: "Child".into() }].into(),
            objects: vec!["direct-track".to_owned()].into(),
            index: FolderIndex::Indexed,
        };
        assert_eq!(projection.direct_collection(source), Some(library::Collection::Objects {
            source, ids: vec!["direct-track".to_owned()].into(),
        }));
        assert_eq!(FolderProjection::Cached(Some(FolderKey::from_raw(9))).direct_collection(source), None);
        assert_eq!(FolderProjection::Cached(None).direct_collection(source), None);
        let empty = FolderProjection::Live {
            folders: Arc::from([]), objects: Arc::from([]), index: FolderIndex::Indexed,
        };
        assert_eq!(empty.direct_collection(source), Some(library::Collection::Objects {
            source, ids: Arc::from([]),
        }));
    }

    #[test]
    fn freequency_folder_shortcut_rejects_paths_outside_selected_root() {
        let root = "smb://host/Music";
        assert!(file_folder_within_scope(root, root));
        assert!(file_folder_within_scope("smb://host/Music/Albums", root));
        assert!(!file_folder_within_scope("smb://host/Music2", root));
        assert!(!file_folder_within_scope("smb://host/Music/../Music2", root));
        assert!(!file_folder_within_scope("smb://host/Music/%2E%2e/Music2", root));
        let root = std::env::temp_dir().join("Music");
        let child = root.join("Artist");
        let sibling = root.with_file_name("Music2");
        let escape = root.join("..").join("Music2");
        let root = root.to_str().unwrap();
        assert!(file_folder_within_scope(child.to_str().unwrap(), root));
        assert!(!file_folder_within_scope(sibling.to_str().unwrap(), root));
        assert!(!file_folder_within_scope(escape.to_str().unwrap(), root));
    }

    #[test]
    fn freequency_folder_status_matches_only_exact_roots_or_components() {
        assert!(in_local_root("smb://host/Music", "smb://host/Music"));
        assert!(in_local_root("smb://host/Music/Albums", "smb://host/Music"));
        assert!(!in_local_root("smb://host/Music2", "smb://host/Music"));
        assert!(!in_local_root("unrelated", ""));
        let root = std::env::temp_dir().join("Music");
        let child = root.join("Artist");
        assert!(in_local_root(child.to_str().unwrap(), root.to_str().unwrap()));
        assert!(!in_local_root(root.with_file_name("Music2").to_str().unwrap(), root.to_str().unwrap()));
    }

    #[test]
    fn freequency_folder_status_is_scoped_and_preserves_index_evidence() {
        use crate::runtime::source::{LocalFolder, SourceSummary};
        let id = library::SourceId::new("local");
        let selected = SelectedLibrary {
            source_id: id.clone(), source_key: library::SourceKey::from_raw(1),
            music_folder_key: None, music_folder_object_id: None,
            music_folders: Arc::from([]), here_only: false,
        };
        let mut configured = ConfiguredSources {
            selected_source_id: Some(id.clone()),
            sources: vec![SourceSummary {
                id: id.clone(), kind: "local".into(), name: "Local".into(),
                half_stars_enabled: false, owns_playlists: false,
                supports_playlist_public: false, smart_playlists: false,
                file_library: true, stores_lyrics_locally: true, unreachable: false,
            }],
            local_folders: vec![LocalFolder {
                root: "smb://host/Music".into(), path: "smb://host/Music".into(),
                location: "Music".into(), name: "Music".into(),
                unavailable: true, unwatched: false,
            }, LocalFolder {
                root: "smb://host/Music2".into(), path: "smb://host/Music2".into(),
                location: "Music2".into(), name: "Music2".into(),
                unavailable: false, unwatched: false,
            }],
            ..Default::default()
        };
        let path = |id: &str| vec![FolderPathItem { id: id.into(), name: id.into() }];
        let missing = path("smb://host/Music/Album");
        let available = path("smb://host/Music2");
        let idle = SourceOperation::Idle;
        assert_eq!(folder_status(&selected, &missing, FolderIndex::Indexed, &configured, &idle),
            Some(FolderStatus::FolderUnavailable));
        assert_eq!(folder_status(&selected, &[], FolderIndex::Root, &configured, &idle),
            Some(FolderStatus::SomeFoldersUnavailable));
        assert_eq!(folder_status(&selected, &available, FolderIndex::NotIndexed, &configured, &idle),
            Some(FolderStatus::NotIndexed));
        assert_eq!(folder_status(&selected, &available, FolderIndex::Unknown, &configured, &idle),
            Some(FolderStatus::Unknown));
        configured.local_folders[0].unavailable = false;
        assert_eq!(folder_status(&selected, &missing, FolderIndex::Indexed, &configured, &idle),
            Some(FolderStatus::Indexed));
        let progress = sources::SourceProgress {
            stage: sources::SourceProgressStage::Tracks, completed: 0, total: None,
        };
        let refreshing = SourceOperation::Refreshing { source_id: id, progress };
        let other_refresh = SourceOperation::Refreshing {
            source_id: library::SourceId::new("other"), progress,
        };
        assert_eq!(folder_status(&selected, &available, FolderIndex::NotIndexed, &configured, &refreshing),
            Some(FolderStatus::Refreshing));
        assert_eq!(folder_status(&selected, &available, FolderIndex::NotIndexed, &configured, &other_refresh),
            Some(FolderStatus::NotIndexed));
        configured.sources[0].unreachable = true;
        assert_eq!(folder_status(&selected, &available, FolderIndex::Indexed, &configured, &idle),
            Some(FolderStatus::SourceUnavailable));
        configured.selected_source_id = Some(library::SourceId::new("other"));
        assert_eq!(folder_status(&selected, &available, FolderIndex::Indexed, &configured, &idle), None);
    }

    #[test]
    fn freequency_folder_shortcut_native_path_must_be_inside_available_local_root() {
        use crate::runtime::source::{LocalFolder, SourceSummary};
        let id = library::SourceId::new("local");
        let selected = SelectedLibrary { source_id: id.clone(), source_key: library::SourceKey::from_raw(1),
            music_folder_key: None, music_folder_object_id: None, music_folders: Arc::from([]), here_only: false };
        let root = std::env::temp_dir().join("Music");
        let path = root.to_string_lossy().to_string();
        let mut configured = ConfiguredSources {
            selected_source_id: Some(id.clone()),
            sources: vec![SourceSummary { id, kind: "local".into(), name: "Local".into(),
                half_stars_enabled: false, owns_playlists: false, supports_playlist_public: false,
                smart_playlists: false, file_library: true, stores_lyrics_locally: true, unreachable: false }],
            local_folders: vec![LocalFolder { root: path.clone(), path, name: "Music".into(),
                location: "Music".into(), unavailable: false, unwatched: false }], ..Default::default()
        };
        let child = root.join("Artist");
        assert!(local_folder_uri(&selected, child.to_str().unwrap(), &configured).is_some());
        assert!(local_folder_uri(&selected, root.with_file_name("Music2").to_str().unwrap(), &configured).is_none());
        assert!(local_folder_uri(&selected, root.join("..").join("Other").to_str().unwrap(), &configured).is_none());
        assert!(local_folder_uri(&selected, "https://example.test/music", &configured).is_none());
        configured.local_folders[0].unavailable = true;
        assert!(local_folder_uri(&selected, child.to_str().unwrap(), &configured).is_none());
    }

    #[test]
    fn missing_nested_folder_never_substitutes_the_root_scope() {
        let root = FolderKey::from_raw(1);
        assert!(exact_cached_folder_scope(true, None, Some(root)).is_err());
        assert_eq!(
            exact_cached_folder_scope(false, None, Some(root)).unwrap(),
            Some(root)
        );
    }
}
