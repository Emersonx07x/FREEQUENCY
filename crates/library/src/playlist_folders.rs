//! Library-owned groups of playlists and smart playlists. A folder holds both kinds and shows
//! on both pages; a playlist may be in several.
use crate::catalog::write::{
    FOLDER_COLUMNS, FolderRow, PLAYLIST_COLUMNS, PlaylistRow as PlaylistHeader, SMART_COLUMNS,
    SmartRow, Write,
};
use crate::*;
use sqlx::SqliteConnection;

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "bindings", derive(uniffi::Record))]
pub struct PlaylistFolderRow {
    pub folder_key: PlaylistFolderKey,
    pub object_id: String,
    pub name: String,
    /// Whether the row was read on the Smart Playlists page, which its page opens on.
    pub smart: bool,
    pub artwork_binding: Option<Vec<u8>>,
    pub track_count: i64,
    pub duration_millis: i64,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "bindings", derive(uniffi::Enum))]
pub enum PlaylistListRow {
    Playlist(PlaylistRow),
    SmartPlaylist(SmartPlaylistRow),
    Folder(PlaylistFolderRow),
}
impl PlaylistListRow {
    pub fn key(&self) -> (u8, i64) {
        match self {
            Self::Playlist(row) => (0, row.playlist_key.raw()),
            Self::SmartPlaylist(row) => (1, row.smart_playlist_key.raw()),
            Self::Folder(row) => (2, row.folder_key.raw()),
        }
    }
}

/// A names-and-memberships projection for navigation. No artwork, playlist
/// entries, totals or smart rule evaluation is needed to display this tree.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SidebarPlaylistEntry {
    pub item: Item,
    pub object_id: String,
    pub name: String,
    pub folders: Vec<PlaylistFolderKey>,
    pub writable: bool,
}

impl Catalog {
    pub async fn sidebar_playlist_entries(
        &self,
        source: Option<SourceKey>,
    ) -> Vec<SidebarPlaylistEntry> {
        use crate::catalog::snapshot::{NO_SOURCE, WRITABLE};
        self.loaded().await;
        let snapshot = self.snapshot();
        let source = source.and_then(|key| snapshot.source_slot(key));
        let memberships = |keys: &[i64]| {
            let mut retained = keys.iter()
                .filter(|key| snapshot.playlist_folders.contains_key(*key))
                .map(|key| PlaylistFolderKey::from_raw(*key))
                .collect::<Vec<_>>();
            retained.sort_by_key(|key| key.raw());
            retained.dedup();
            retained
        };
        let keys_by_object = snapshot.playlist_folders.values()
            .map(|folder| (folder.object.as_str(), PlaylistFolderKey::from_raw(folder.key)))
            .collect::<std::collections::HashMap<_, _>>();
        let mut entries = snapshot.playlist_folders.values().map(|folder| SidebarPlaylistEntry {
            item: Item::PlaylistFolder(PlaylistFolderKey::from_raw(folder.key)),
            object_id: folder.object.clone(),
            name: folder.name.clone(),
            folders: keys_by_object.get(folder.parent_object.as_str()).copied().into_iter().collect(),
            writable: false,
        }).collect::<Vec<_>>();
        // Match the normal playlist page's source boundary and listing rules.
        entries.extend(snapshot.playlists.iter().filter(|(_, record)| {
            snapshot.listed_playlist(record)
                && (record.source == NO_SOURCE || source == Some(record.source))
        }).map(|(_, record)| SidebarPlaylistEntry {
            item: Item::Playlist(PlaylistKey::from_raw(record.key)),
            object_id: snapshot.text(record.object).to_owned(),
            name: snapshot.text(record.name).to_owned(),
            folders: memberships(&record.folders),
            writable: record.flags & WRITABLE != 0,
        }));
        entries.extend(snapshot.smart_playlists.values().map(|record| SidebarPlaylistEntry {
            item: Item::Smart(SmartPlaylistKey::from_raw(record.key)),
            object_id: record.object.clone(),
            name: record.name.clone(),
            folders: memberships(&record.folders),
            writable: false,
        }));
        entries
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "bindings", derive(uniffi::Enum))]
pub enum PlaylistFolderMember {
    Playlist { key: PlaylistKey },
    SmartPlaylist { key: SmartPlaylistKey },
}

/// A member's membership table, its key column there and its key.
fn member_relation(member: &PlaylistFolderMember) -> (&'static str, &'static str, i64) {
    match member {
        PlaylistFolderMember::Playlist { key } => {
            ("playlist_folder_playlists", "playlist_key", key.raw())
        }
        PlaylistFolderMember::SmartPlaylist { key } => (
            "playlist_folder_smart_playlists",
            "smart_playlist_key",
            key.raw(),
        ),
    }
}

/// Stages a member's row again, which lists the folders it is in.
async fn stage_member(write: &mut Write<'_>, member: &PlaylistFolderMember) -> LibraryResult<()> {
    let connection = write.connection().await?;
    match member {
        PlaylistFolderMember::Playlist { key } => {
            let row: Option<PlaylistHeader> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
                "SELECT {PLAYLIST_COLUMNS} FROM playlists WHERE playlist_key=?1"
            )))
            .bind(key.raw())
            .fetch_optional(connection)
            .await?;
            if let Some(row) = row {
                write.put_playlist(row);
            }
        }
        PlaylistFolderMember::SmartPlaylist { key } => {
            let row: Option<SmartRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
                "SELECT {SMART_COLUMNS} FROM smart_playlists WHERE smart_playlist_key=?1"
            )))
            .bind(key.raw())
            .fetch_optional(connection)
            .await?;
            if let Some(row) = row {
                write.put_smart(row);
            }
        }
    }
    Ok(())
}

pub(crate) async fn add_to_folder_on(
    write: &mut Write<'_>,
    members: &[PlaylistFolderMember],
    folder: PlaylistFolderKey,
) -> LibraryResult<()> {
    for member in members {
        let (table, column, key) = member_relation(member);
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "INSERT OR IGNORE INTO {table}({column},folder_key) VALUES(?1,?2)"
        )))
        .bind(key)
        .bind(folder)
        .execute(write.connection().await?)
        .await?;
        stage_member(write, member).await?;
    }
    Ok(())
}

/// Puts `member` in exactly the folders of these object ids that exist.
pub(crate) async fn set_folders_on(
    write: &mut Write<'_>,
    member: &PlaylistFolderMember,
    folders: &[String],
) -> LibraryResult<()> {
    let (table, column, key) = member_relation(member);
    let folders = serde_json::to_string(folders)?;
    let named = "SELECT folder_key FROM playlist_folders WHERE object_id IN(SELECT value FROM json_each(?2))";
    let connection = write.connection().await?;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DELETE FROM {table} WHERE {column}=?1 AND folder_key NOT IN({named})"
    )))
    .bind(key)
    .bind(&folders)
    .execute(&mut *connection)
    .await?;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "INSERT OR IGNORE INTO {table}({column},folder_key) SELECT ?1,folder_key FROM({named})"
    )))
    .bind(key)
    .bind(&folders)
    .execute(connection)
    .await?;
    stage_member(write, member).await
}

/// The object ids of a JSON list a statement built.
pub(crate) fn object_ids(json: &str) -> Vec<String> {
    serde_json::from_str(json).unwrap_or_default()
}

fn folder_name(name: &str) -> LibraryResult<&str> {
    let name = name.trim();
    if name.is_empty() {
        return Err(LibraryError::InvalidRequest(
            "Folder name cannot be empty".into(),
        ));
    }
    Ok(name)
}
impl Catalog {
    pub async fn create_playlist_folder(&self, name: &str) -> LibraryResult<PlaylistFolderKey> {
        self.create_playlist_subfolder(name, None).await
    }

    pub async fn create_playlist_subfolder(&self, name: &str, parent: Option<PlaylistFolderKey>) -> LibraryResult<PlaylistFolderKey> {
        let name = folder_name(name)?;
        let mut write = self.write().await?;
        let parent_object = match parent {
            Some(key) => sqlx::query_scalar::<_, String>("SELECT object_id FROM playlist_folders WHERE folder_key=?1")
                .bind(key).fetch_one(write.connection().await?).await?,
            None => String::new(),
        };
        let row: FolderRow = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "INSERT INTO playlist_folders(object_id,name,parent_object) VALUES('rufin:playlist-folder:'||lower(hex(randomblob(16))),?1,?2) RETURNING {FOLDER_COLUMNS}"
        ))).bind(name).bind(parent_object).fetch_one(write.connection().await?).await?;
        let key = PlaylistFolderKey::from_raw(row.0);
        write.put_folder(row);
        write.commit().await?;
        Ok(key)
    }
    /// Move a folder by its stable object identity. The Store writer serializes validation
    /// and update; moving an ancestor inside itself or a descendant is rejected.
    pub async fn move_playlist_folder(
        &self, key: PlaylistFolderKey, parent: Option<PlaylistFolderKey>,
    ) -> LibraryResult<()> {
        let mut write = self.write().await?;
        let connection = write.connection().await?;
        let child: String = sqlx::query_scalar("SELECT object_id FROM playlist_folders WHERE folder_key=?1")
            .bind(key).fetch_one(&mut *connection).await?;
        let parent = match parent {
            Some(parent) => sqlx::query_scalar::<_, String>("SELECT object_id FROM playlist_folders WHERE folder_key=?1")
                .bind(parent).fetch_one(&mut *connection).await?,
            None => String::new(),
        };
        let cycle: bool = sqlx::query_scalar(
            "WITH RECURSIVE ancestors(id) AS (SELECT ?2 UNION SELECT f.parent_object FROM playlist_folders f JOIN ancestors a ON f.object_id=a.id WHERE f.parent_object<>'') SELECT EXISTS(SELECT 1 FROM ancestors WHERE id=?1)")
            .bind(&child).bind(&parent).fetch_one(&mut *connection).await?;
        if cycle {
            return Err(LibraryError::InvalidRequest("A folder cannot be moved into itself or its descendants".into()));
        }
        let row: Option<FolderRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "UPDATE playlist_folders SET parent_object=?2 WHERE folder_key=?1 AND parent_object<>?2 RETURNING {FOLDER_COLUMNS}"
        ))).bind(key).bind(parent).fetch_optional(connection).await?;
        if let Some(row) = row { write.put_folder(row); }
        write.commit().await?;
        Ok(())
    }

    /// Move the dragged occurrence, preserving a playlist's other existing memberships.
    /// An explicit move to root removes all memberships. Never delete the playlist itself.
    pub async fn move_playlist_members(
        &self, members: &[PlaylistFolderMember], from: Option<PlaylistFolderKey>,
        to: Option<PlaylistFolderKey>,
    ) -> LibraryResult<()> {
        if to.is_some() && from == to { return Ok(()); }
        let mut write = self.write().await?;
        if let Some(from) = from {
            for member in members {
                let (table, column, key) = member_relation(member);
                let exists: bool = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
                    "SELECT EXISTS(SELECT 1 FROM {table} WHERE {column}=?1 AND folder_key=?2)"
                ))).bind(key).bind(from).fetch_one(write.connection().await?).await?;
                if !exists { return Err(LibraryError::InvalidRequest("Original playlist membership no longer exists".into())); }
            }
        }
        if let Some(to) = to {
            let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM playlist_folders WHERE folder_key=?1)")
                .bind(to).fetch_one(write.connection().await?).await?;
            if !exists { return Err(LibraryError::InvalidRequest("Destination folder no longer exists".into())); }
            add_to_folder_on(&mut write, members, to).await?;
        }
        for member in members {
            let (table, column, key) = member_relation(member);
            if to.is_none() || from.is_some() {
                sqlx::query(sqlx::AssertSqlSafe(format!(
                    "DELETE FROM {table} WHERE {column}=?1 AND (?2 IS NULL OR folder_key=?2)"
                ))).bind(key).bind(if to.is_none() { None } else { from })
                    .execute(write.connection().await?).await?;
            }
            stage_member(&mut write, member).await?;
        }
        write.commit().await?;
        Ok(())
    }

    pub async fn rename_playlist_folder(
        &self,
        key: PlaylistFolderKey,
        name: &str,
    ) -> LibraryResult<()> {
        let name = folder_name(name)?;
        let mut write = self.write().await?;
        let row: Option<FolderRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "UPDATE playlist_folders SET name=?2 WHERE folder_key=?1 AND name IS NOT ?2 RETURNING {FOLDER_COLUMNS}"
        )))
        .bind(key)
        .bind(name)
        .fetch_optional(write.connection().await?)
        .await?;
        if let Some(row) = row {
            write.put_folder(row);
        }
        write.commit().await?;
        Ok(())
    }
    /// Deletes playlist folders in one Write; their members' rows say they left them. The
    /// object id of each folder that went.
    pub async fn delete_playlist_folders(
        &self,
        keys: &[PlaylistFolderKey],
    ) -> LibraryResult<Vec<String>> {
        if keys.is_empty() {
            return Ok(Vec::new());
        }
        let keys = serde_json::to_string(keys)?;
        let folders = "(SELECT value FROM json_each(?1))";
        let mut write = self.write().await?;
        let playlists: Vec<i64> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT DISTINCT playlist_key FROM playlist_folder_playlists WHERE folder_key IN{folders}"
        )))
        .bind(&keys)
        .fetch_all(write.connection().await?)
        .await?;
        let smart: Vec<i64> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT DISTINCT smart_playlist_key FROM playlist_folder_smart_playlists WHERE folder_key IN{folders}"
        )))
        .bind(&keys)
        .fetch_all(write.connection().await?)
        .await?;
        let children: Vec<FolderRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "UPDATE playlist_folders SET parent_object='' WHERE parent_object IN (SELECT object_id FROM playlist_folders WHERE folder_key IN{folders}) RETURNING {FOLDER_COLUMNS}"
        ))).bind(&keys).fetch_all(write.connection().await?).await?;
        for child in children { write.put_folder(child); }
        let deleted: Vec<(i64, String)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "DELETE FROM playlist_folders WHERE folder_key IN{folders} RETURNING folder_key,object_id"
        )))
        .bind(&keys)
        .fetch_all(write.connection().await?)
        .await?;
        let members = playlists
            .into_iter()
            .map(|key| PlaylistFolderMember::Playlist {
                key: PlaylistKey::from_raw(key),
            })
            .chain(
                smart
                    .into_iter()
                    .map(|key| PlaylistFolderMember::SmartPlaylist {
                        key: SmartPlaylistKey::from_raw(key),
                    }),
            );
        for member in members {
            stage_member(&mut write, &member).await?;
        }
        for (key, _) in &deleted {
            write.remove_folder(*key);
        }
        write.commit().await?;
        Ok(deleted.into_iter().map(|(_, object)| object).collect())
    }
    /// The selectable destination folder names, disambiguated by their path.
    pub fn playlist_move_choices(&self, moving_folder: Option<PlaylistFolderKey>) -> Vec<(PlaylistFolderKey, String)> {
        let snapshot = self.snapshot();
        let by_id = snapshot.playlist_folders.values()
            .map(|folder| (folder.object.as_str(), folder)).collect::<std::collections::HashMap<_, _>>();
        let mut choices = Vec::new();
        for folder in snapshot.playlist_folders.values() {
            let mut names = Vec::new();
            let mut seen = std::collections::HashSet::new();
            let mut next = Some(folder);
            let mut valid = true;
            while let Some(at) = next {
                if moving_folder.is_some_and(|key| key.raw() == at.key) || !seen.insert(at.key) {
                    valid = false;
                    break;
                }
                names.push(at.name.as_str());
                next = by_id.get(at.parent_object.as_str()).copied();
            }
            if valid {
                names.reverse();
                choices.push((PlaylistFolderKey::from_raw(folder.key), names.join(" / ")));
            }
        }
        choices.sort_by_cached_key(|(_, name)| name.to_lowercase());
        choices
    }

    /// The folders a playlist or smart playlist is in.
    pub fn playlist_member_folders(&self, member: &PlaylistFolderMember) -> Vec<PlaylistFolderKey> {
        let snapshot = self.snapshot();
        let folders = match member {
            PlaylistFolderMember::Playlist { key } => snapshot
                .playlists
                .get(key.raw())
                .map(|playlist| playlist.folders.to_vec()),
            PlaylistFolderMember::SmartPlaylist { key } => snapshot
                .smart_playlists
                .get(&key.raw())
                .map(|smart| smart.folders.clone()),
        };
        folders
            .unwrap_or_default()
            .into_iter()
            .map(PlaylistFolderKey::from_raw)
            .collect()
    }
    pub async fn add_to_playlist_folder(
        &self,
        members: &[PlaylistFolderMember],
        folder: PlaylistFolderKey,
    ) -> LibraryResult<()> {
        let mut write = self.write().await?;
        add_to_folder_on(&mut write, members, folder).await?;
        write.commit().await?;
        Ok(())
    }
    /// Takes playlists and smart playlists out of `folder`, or out of every folder.
    pub async fn remove_from_playlist_folder(
        &self,
        members: &[PlaylistFolderMember],
        folder: Option<PlaylistFolderKey>,
    ) -> LibraryResult<()> {
        let mut write = self.write().await?;
        for member in members {
            let (table, column, key) = member_relation(member);
            sqlx::query(sqlx::AssertSqlSafe(format!(
                "DELETE FROM {table} WHERE {column}=?1 AND (?2 IS NULL OR folder_key=?2)"
            )))
            .bind(key)
            .bind(folder)
            .execute(write.connection().await?)
            .await?;
            stage_member(&mut write, member).await?;
        }
        write.commit().await?;
        Ok(())
    }
    /// Playlist folders whose names hold `filter`, by name, without those every one of
    /// `members` is already in.
    pub fn playlist_folder_choices(
        &self,
        filter: &str,
        members: &[PlaylistFolderMember],
    ) -> Vec<(PlaylistFolderKey, String)> {
        let holds = crate::playlists::name_holds(filter);
        let held = members
            .iter()
            .map(|member| self.playlist_member_folders(member))
            .collect::<Vec<_>>();
        let snapshot = self.snapshot();
        let mut folders = snapshot
            .playlist_folders
            .values()
            .filter(|folder| {
                holds(&folder.name)
                    && (held.is_empty()
                        || !held.iter().all(|folders| {
                            folders.contains(&PlaylistFolderKey::from_raw(folder.key))
                        }))
            })
            .map(|folder| (folder.name.to_lowercase(), folder.key, folder.name.clone()))
            .collect::<Vec<_>>();
        folders.sort();
        folders
            .into_iter()
            .map(|(_, key, name)| (PlaylistFolderKey::from_raw(key), name))
            .collect()
    }
}

/// A playlist folder by object id.
#[derive(Clone, Debug, PartialEq)]
pub struct PlaylistFolderCopy {
    pub object_id: String,
    pub name: String,
    pub parent_object: Option<String>,
}

impl Catalog {
    /// Every playlist folder by object id.
    pub async fn playlist_folder_copies(&self) -> Vec<PlaylistFolderCopy> {
        self.loaded().await;
        self.snapshot()
            .playlist_folders
            .values()
            .map(|folder| PlaylistFolderCopy {
                object_id: folder.object.clone(),
                name: folder.name.clone(),
                parent_object: Some(folder.parent_object.clone()),
            })
            .collect()
    }

    /// Creates or renames playlist folders by object id, in one Write.
    pub async fn put_playlist_folders(&self, folders: &[PlaylistFolderCopy]) -> LibraryResult<()> {
        let folders = folders
            .iter()
            .map(|folder| Ok((&folder.object_id, folder_name(&folder.name)?, &folder.parent_object)))
            .collect::<LibraryResult<Vec<_>>>()?;
        if folders.is_empty() {
            return Ok(());
        }
        let mut write = self.write().await?;
        let rows: Vec<FolderRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "INSERT INTO playlist_folders(object_id,name,parent_object)
             SELECT value->>0,value->>1,coalesce(value->>2,'') FROM json_each(?1) WHERE true
             ON CONFLICT(object_id) DO UPDATE SET name=excluded.name,
             parent_object=coalesce((SELECT value->>2 FROM json_each(?1) WHERE value->>0=excluded.object_id),playlist_folders.parent_object)
             RETURNING {FOLDER_COLUMNS}"
        )))
        .bind(serde_json::to_string(&folders)?)
        .fetch_all(write.connection().await?)
        .await?;
        for row in rows {
            write.put_folder(row);
        }
        for row in clear_folder_cycles(write.connection().await?).await? {
            write.put_folder(row);
        }
        write.commit().await?;
        Ok(())
    }
}

/// Remote/imported relationships can arrive together or out of order. Break only
/// edges belonging to cycles, in the same transaction, so all folders remain reachable.
async fn clear_folder_cycles(connection: &mut SqliteConnection) -> LibraryResult<Vec<FolderRow>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "WITH RECURSIVE ancestry(origin,ancestor) AS (
           SELECT object_id,parent_object FROM playlist_folders WHERE parent_object<>''
           UNION SELECT a.origin,f.parent_object FROM ancestry a JOIN playlist_folders f ON f.object_id=a.ancestor WHERE f.parent_object<>''
         ) UPDATE playlist_folders SET parent_object='' WHERE object_id IN
           (SELECT origin FROM ancestry WHERE origin=ancestor) RETURNING {FOLDER_COLUMNS}"
    ))).fetch_all(connection).await?)
}

/// A line of a backup's folder file. `smart` and `cover` are written for older Rufin, which
/// needs them; a folder holds both kinds and its cover is its first member's.
#[derive(serde::Serialize, serde::Deserialize)]
enum FolderRecord {
    Folder {
        id: String,
        name: String,
        #[serde(default)]
        parent_object: String,
        #[serde(default)]
        smart: bool,
    },
    Playlist {
        folder: String,
        source: Option<String>,
        id: String,
        #[serde(default)]
        cover: bool,
    },
    SmartPlaylist {
        folder: String,
        id: String,
        #[serde(default)]
        cover: bool,
    },
}
fn write_record(output: &mut impl std::io::Write, record: &FolderRecord) -> LibraryResult<()> {
    serde_json::to_writer(&mut *output, record)?;
    output.write_all(b"\n")?;
    Ok(())
}
pub(crate) async fn export_on(
    connection: &mut SqliteConnection,
    mut output: impl std::io::Write,
) -> LibraryResult<()> {
    use futures_util::TryStreamExt;
    let mut folders = sqlx::query_as::<_, (String, String, String)>(
        "SELECT object_id,name,parent_object FROM playlist_folders ORDER BY folder_key",
    )
    .fetch(&mut *connection);
    while let Some((id, name, parent_object)) = folders.try_next().await? {
        write_record(
            &mut output,
            &FolderRecord::Folder {
                id,
                name,
                parent_object,
                smart: false,
            },
        )?;
    }
    drop(folders);
    let mut members = sqlx::query_as::<_, (String, Option<String>, String)>("SELECT folder.object_id,source.object_id,playlist.object_id FROM playlist_folder_playlists member JOIN playlist_folders folder USING(folder_key) JOIN playlists playlist USING(playlist_key) LEFT JOIN sources source USING(source_key) ORDER BY member.folder_key,member.playlist_key").fetch(&mut *connection);
    while let Some((folder, source, id)) = members.try_next().await? {
        write_record(
            &mut output,
            &FolderRecord::Playlist {
                folder,
                source,
                id,
                cover: false,
            },
        )?;
    }
    drop(members);
    let mut members = sqlx::query_as::<_, (String, String)>("SELECT folder.object_id,playlist.object_id FROM playlist_folder_smart_playlists member JOIN playlist_folders folder USING(folder_key) JOIN smart_playlists playlist USING(smart_playlist_key) ORDER BY member.folder_key,member.smart_playlist_key").fetch(&mut *connection);
    while let Some((folder, id)) = members.try_next().await? {
        write_record(
            &mut output,
            &FolderRecord::SmartPlaylist {
                folder,
                id,
                cover: false,
            },
        )?;
    }
    Ok(())
}
pub(crate) async fn import_on(
    connection: &mut SqliteConnection,
    input: impl std::io::BufRead,
) -> LibraryResult<()> {
    for line in input.lines() {
        match serde_json::from_str::<FolderRecord>(&line?)? {
            FolderRecord::Folder { id, name, parent_object, .. } => {
                sqlx::query("INSERT INTO playlist_folders(object_id,name,parent_object) VALUES(?1,?2,?3)")
                    .bind(id)
                    .bind(name)
                    .bind(parent_object)
                    .execute(&mut *connection)
                    .await?;
            }
            FolderRecord::Playlist {
                folder, source, id, ..
            } => {
                sqlx::query("INSERT OR IGNORE INTO playlist_folder_playlists(playlist_key,folder_key) SELECT playlist.playlist_key,folder.folder_key FROM playlists playlist JOIN playlist_folders folder ON folder.object_id=?3 WHERE playlist.object_id=?1 AND (playlist.owner='rufin' OR playlist.source_key IS(SELECT source_key FROM sources WHERE object_id=?2))").bind(&id).bind(&source).bind(&folder).execute(&mut *connection).await?;
            }
            FolderRecord::SmartPlaylist { folder, id, .. } => {
                sqlx::query("INSERT OR IGNORE INTO playlist_folder_smart_playlists(smart_playlist_key,folder_key) SELECT playlist.smart_playlist_key,folder.folder_key FROM smart_playlists playlist JOIN playlist_folders folder ON folder.object_id=?2 WHERE playlist.object_id=?1").bind(&id).bind(&folder).execute(&mut *connection).await?;
            }
        }
    }
    clear_folder_cycles(connection).await?;
    Ok(())
}

#[cfg(test)]
mod sidebar_tree_tests {
    use super::*;

    #[tokio::test]
    async fn freequency_sidebar_nested_folders_move_reject_cycle_and_preserve_members() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite3");
        let catalog = Catalog::open(&path).await.unwrap();
        let root = catalog.create_playlist_folder("Root").await.unwrap();
        let child = catalog.create_playlist_subfolder("Child", Some(root)).await.unwrap();
        let other = catalog.create_playlist_folder("Other").await.unwrap();
        assert!(catalog.move_playlist_folder(root, Some(child)).await.is_err());
        assert!(catalog.move_playlist_folder(root, Some(root)).await.is_err());
        let (key, _) = catalog.create_playlist("Mix", &MemberSelection::Uris(Vec::new().into())).await.unwrap().unwrap();
        let member = PlaylistFolderMember::Playlist { key };
        catalog.add_to_playlist_folder(&[member.clone()], root).await.unwrap();
        catalog.add_to_playlist_folder(&[member.clone()], other).await.unwrap();
        catalog.move_playlist_members(&[member.clone()], Some(root), Some(child)).await.unwrap();
        let held = catalog.playlist_member_folders(&member);
        assert_eq!(held.len(), 2);
        assert!(held.contains(&child) && held.contains(&other));
        catalog.move_playlist_folder(child, Some(other)).await.unwrap();
        let entries = catalog.sidebar_playlist_entries(None).await;
        assert_eq!(entries.iter().find(|entry| entry.item == Item::PlaylistFolder(child)).unwrap().folders, vec![other]);
        catalog.delete_playlist_folders(&[other]).await.unwrap();
        assert!(catalog.sidebar_playlist_entries(None).await.iter()
            .find(|entry| entry.item == Item::PlaylistFolder(child)).unwrap().folders.is_empty());
        assert_eq!(catalog.playlist_member_folders(&member), vec![child]);
        catalog.move_playlist_members(&[member.clone()], Some(child), None).await.unwrap();
        assert!(catalog.playlist_member_folders(&member).is_empty());
    }

    #[tokio::test]
    async fn freequency_sidebar_playlist_projection_preserves_memberships() {
        let dir = tempfile::tempdir().unwrap();
        let catalog = Catalog::open(dir.path().join("library.sqlite3")).await.unwrap();
        let a = catalog.create_playlist_folder("A").await.unwrap();
        let b = catalog.create_playlist_folder("B").await.unwrap();
        let (key, object_id) = catalog.create_playlist("Mix", &MemberSelection::Uris(Vec::new().into()))
            .await.unwrap().unwrap();
        let member = PlaylistFolderMember::Playlist { key };
        catalog.add_to_playlist_folder(&[member.clone()], a).await.unwrap();
        catalog.add_to_playlist_folder(&[member.clone()], b).await.unwrap();
        let entries = catalog.sidebar_playlist_entries(None).await;
        let mix = entries.iter().find(|row| row.item == Item::Playlist(key)).unwrap();
        assert_eq!(mix.object_id, object_id);
        assert_eq!(mix.name, "Mix");
        assert!(mix.writable);
        assert_eq!(mix.folders.len(), 2);
        assert!(mix.folders.contains(&a) && mix.folders.contains(&b));
        catalog.remove_from_playlist_folder(&[member], Some(a)).await.unwrap();
        let entries = catalog.sidebar_playlist_entries(None).await;
        assert_eq!(entries.iter().find(|row| row.item == Item::Playlist(key)).unwrap().folders, vec![b]);
    }
}
