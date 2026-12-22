//! Album and artist views, collection choices and album release lookups. Rows, orders, totals
//! and pictures come from the resident Catalog.

use crate::catalog::views::Context;
use crate::{
    ArtistKey, Catalog, FolderKey, GenreKey, LibraryField, LibraryResult, ListKind, ListRead, Read,
    ReadCancellation, SourceKey,
};

#[derive(Clone, Debug)]
pub struct GenreChoice {
    pub genre_key: GenreKey,
    pub object_id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[cfg_attr(feature = "bindings", derive(uniffi::Record))]
pub struct AlbumArtistLink {
    pub artist_key: ArtistKey,
    pub media_uri: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[cfg_attr(feature = "bindings", derive(uniffi::Record))]
pub struct AlbumGenreLink {
    pub genre_key: GenreKey,
    pub name: String,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "bindings", derive(uniffi::Enum))]
pub enum AlbumReleaseClass {
    Album,
    Ep,
    Single,
    Live,
    Collection,
    Soundtrack,
    Remix,
    Demo,
    Other,
}

impl AlbumReleaseClass {
    /// Every class, in the order of an artist's releases.
    pub const COUNT: usize = 9;
    pub const ALL: [Self; Self::COUNT] = [
        Self::Album,
        Self::Ep,
        Self::Single,
        Self::Live,
        Self::Collection,
        Self::Soundtrack,
        Self::Remix,
        Self::Demo,
        Self::Other,
    ];

    /// Its place in an artist's releases, and its code in `albums.flags`.
    pub(crate) fn code(self) -> u16 {
        self as u16
    }

    /// The class a resident album record holds.
    pub(crate) fn of(flags: u16) -> Self {
        let code = (flags & crate::catalog::snapshot::RELEASE_MASK)
            >> crate::catalog::snapshot::RELEASE_SHIFT;
        Self::ALL
            .get(usize::from(code))
            .copied()
            .unwrap_or(Self::Album)
    }

    /// The class an `albums.flags` column holds.
    pub(crate) fn stored(flags: i64) -> Self {
        Self::ALL
            .get((flags >> crate::schema::ALBUM_RELEASE_SHIFT & 0b1111) as usize)
            .copied()
            .unwrap_or(Self::Album)
    }
}

/// The presentation categories of a discography. These are user preferences, never
/// stored in album flags or written into music files. AlbumReleaseClass remains the source fact.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiscographyCategory {
    Studio,
    Live,
    Ep,
    Single,
    Compilation,
    BSides,
    Soundtrack,
    Remix,
    Demo,
    Other,
}

impl DiscographyCategory {
    pub const COUNT: usize = 10;
    pub const ALL: [Self; Self::COUNT] = [
        Self::Studio, Self::Live, Self::Ep, Self::Single, Self::Compilation,
        Self::BSides, Self::Soundtrack, Self::Remix, Self::Demo, Self::Other,
    ];

    pub fn index(self) -> usize { self as usize }

    pub fn automatic(class: AlbumReleaseClass) -> Self {
        match class {
            AlbumReleaseClass::Album => Self::Studio,
            AlbumReleaseClass::Live => Self::Live,
            AlbumReleaseClass::Ep => Self::Ep,
            AlbumReleaseClass::Single => Self::Single,
            AlbumReleaseClass::Collection => Self::Compilation,
            AlbumReleaseClass::Soundtrack => Self::Soundtrack,
            AlbumReleaseClass::Remix => Self::Remix,
            AlbumReleaseClass::Demo => Self::Demo,
            AlbumReleaseClass::Other => Self::Other,
        }
    }
}

/// An artist page's release groups: manual or automatic categories, then Appears On.
/// An appearance remains an appearance even if the album has a manual category.
pub const ARTIST_RELEASE_GROUPS: usize = DiscographyCategory::COUNT + 1;
pub const APPEARS_ON_GROUP: usize = DiscographyCategory::COUNT;

pub type DiscographyOverrides = std::collections::BTreeMap<String, DiscographyCategory>;

/// Read both the current group order and the old ten-slot search array (Album, EP, Single,
/// Live, Collection, Soundtrack, Remix, Demo, Other, Appears On). Preserve old search terms.
pub fn deserialize_artist_release_filters<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<[String; ARTIST_RELEASE_GROUPS]>, D::Error> {
    use serde::Deserialize;
    let Some(values) = Option::<Vec<String>>::deserialize(deserializer)? else { return Ok(None) };
    if values.len() == ARTIST_RELEASE_GROUPS {
        return values.try_into().map(Some).map_err(|_| serde::de::Error::custom("invalid release filters"));
    }
    if values.len() != 10 {
        return Err(serde::de::Error::custom("invalid release filter count"));
    }
    let mut converted = std::array::from_fn(|_| String::new());
    for (value, index) in values.into_iter().zip([0, 2, 3, 1, 4, 6, 7, 8, 9, 10]) {
        converted[index] = value;
    }
    Ok(Some(converted))
}

pub(crate) fn deserialize_artist_release_filters_arc<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<std::sync::Arc<[String; ARTIST_RELEASE_GROUPS]>>, D::Error> {
    deserialize_artist_release_filters(deserializer).map(|filters| filters.map(std::sync::Arc::new))
}

/// Release type tags as albums keep them: trimmed, lowercase and without repeats.
pub fn normalize_release_types(types: impl IntoIterator<Item = impl AsRef<str>>) -> Vec<String> {
    let mut values = Vec::new();
    for release_type in types {
        let value = release_type.as_ref().trim().to_lowercase();
        if !value.is_empty() && !values.contains(&value) {
            values.push(value);
        }
    }
    values
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "bindings", derive(uniffi::Record))]
pub struct CollectionSummary {
    pub album_count: i64,
    pub track_count: i64,
    pub duration_millis: i64,
    pub downloaded_count: i64,
    /// Tracks that are a video or have one paired.
    pub video_count: i64,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "bindings", derive(uniffi::Record))]
pub struct AlbumLinks {
    pub album_artists: Vec<AlbumArtistLink>,
    pub genres: Vec<AlbumGenreLink>,
}

/// The full view of one album, for detail headers and editors: its row and its whole metadata.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "bindings", derive(uniffi::Record))]
pub struct AlbumView {
    pub row: crate::AlbumRow,
    pub metadata: crate::AlbumMetadata,
}

/// The full view of one artist, for detail headers and editors.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "bindings", derive(uniffi::Record))]
pub struct ArtistView {
    pub row: crate::ArtistRow,
    pub musicbrainz_artist_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FolderChoice {
    pub folder_key: FolderKey,
    pub object_id: String,
    pub name: String,
}

impl Catalog {
    /// Letter sections of names in the order given.
    pub async fn ordered_name_sections<'a>(
        &self,
        names: impl Iterator<Item = &'a str>,
        _cancellation: &ReadCancellation,
    ) -> LibraryResult<Vec<crate::ScrollSection>> {
        Ok(crate::catalog::views::sections(
            names.map(|name| Some(crate::catalog::views::bucket(name))),
        ))
    }

    /// Genres of a source's music folder whose names match `filter`, by title: how many match
    /// and the ones in `range`.
    pub async fn genre_choices(
        &self,
        source: SourceKey,
        folder: Option<FolderKey>,
        filter: &str,
        range: std::ops::Range<usize>,
        cancellation: &ReadCancellation,
    ) -> LibraryResult<(usize, Vec<GenreChoice>)> {
        let read = ListRead {
            folder,
            filter: filter.to_owned(),
            ..ListRead::new(ListKind::Genres, Some(source), LibraryField::Title)
        };
        let order = self.order(&Read::List(read), cancellation).await?;
        let snapshot = self.snapshot();
        let choices = order
            .items(range)
            .into_iter()
            .filter_map(|item| match item {
                crate::Item::Genre(key) => {
                    let genre = snapshot.tags.get(key.raw())?;
                    Some(GenreChoice {
                        genre_key: key,
                        object_id: snapshot.text(genre.object).to_owned(),
                        name: snapshot.text(genre.name).to_owned(),
                    })
                }
                _ => None,
            })
            .collect();
        Ok((order.len(), choices))
    }

    /// Track URIs of a source's latest albums in music folder `folder`, each album whole.
    pub async fn latest_album_track_order(
        &self,
        source: SourceKey,
        folder: Option<FolderKey>,
        album_limit: usize,
        cancellation: &ReadCancellation,
    ) -> LibraryResult<Vec<String>> {
        let read = ListRead {
            folder,
            descending: true,
            ..ListRead::new(ListKind::Albums, Some(source), LibraryField::DateAdded)
        };
        let order = self.order(&Read::List(read), cancellation).await?;
        let tracks = {
            let snapshot = self.snapshot();
            let context = Context::new(&snapshot);
            let mut albums = order
                .items(0..album_limit.clamp(1, 100))
                .into_iter()
                .filter_map(|item| match item {
                    crate::Item::Album(key) => snapshot
                        .albums
                        .slot(key.raw())
                        .map(|slot| (key.raw(), slot)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            albums.sort_unstable();
            let mut members = context.album_tracks(
                &self.derived(&context, None),
                &albums.iter().map(|(_, slot)| *slot).collect::<Vec<_>>(),
            );
            albums
                .into_iter()
                .flat_map(|(_, slot)| members.remove(&slot).unwrap_or_default())
                .filter_map(|slot| snapshot.tracks.key_of(slot))
                .collect::<Vec<_>>()
        };
        let mut connection = self.acquire_loaded(cancellation).await?;
        Ok(sqlx::query_scalar("SELECT track.media_uri FROM json_each(?1) requested JOIN tracks track ON track.track_key=requested.value ORDER BY CAST(requested.key AS INTEGER)")
            .bind(serde_json::to_string(&tracks)?)
            .fetch_all(&mut *connection)
            .await?)
    }

    /// The MusicBrainz release identities of albums no source typed, which have no answer yet.
    pub async fn untyped_release_identities(&self) -> LibraryResult<Vec<String>> {
        let mut connection = self.acquire_reader().await?;
        Ok(sqlx::query_scalar("SELECT DISTINCT release_identity FROM albums WHERE release_identity IS NOT NULL AND release_identity NOT IN(SELECT identity FROM musicbrainz_release_types)")
            .fetch_all(&mut *connection)
            .await?)
    }

    /// Keeps MusicBrainz's release types for these identities, none for one it does not
    /// know, and resolves their albums.
    pub async fn accept_release_types(
        &self,
        answers: &[(String, Vec<String>)],
    ) -> LibraryResult<()> {
        let mut write = self.write().await?;
        let answers = serde_json::to_string(answers)?;
        sqlx::query("INSERT INTO musicbrainz_release_types(identity,release_types) SELECT value->>0,jsonb(value->1) FROM json_each(?1) WHERE true ON CONFLICT(identity) DO UPDATE SET release_types=excluded.release_types")
            .bind(&answers)
            .execute(write.connection().await?)
            .await?;
        let albums: Vec<i64> = sqlx::query_scalar("SELECT album_key FROM albums WHERE release_identity IN(SELECT value->>0 FROM json_each(?1))")
            .bind(&answers)
            .fetch_all(write.connection().await?)
            .await?;
        crate::catalog::albums::resolve(&mut write, &albums.into_iter().collect()).await?;
        write.commit().await?;
        Ok(())
    }

    /// A source's music folders by name, at most 256, for the music-folder chooser.
    pub fn music_folders(&self, source: SourceKey) -> Vec<FolderChoice> {
        use crate::catalog::snapshot::Packed;
        let snapshot = self.snapshot();
        let Some(owner) = snapshot.source_slot(source) else {
            return Vec::new();
        };
        let mut folders = snapshot
            .folders
            .iter()
            .filter(|(_, folder)| folder.source == owner && folder.indexed())
            .map(|(_, folder)| {
                (
                    snapshot.name_sort(folder.name, folder.sort),
                    folder.key,
                    folder,
                )
            })
            .collect::<Vec<_>>();
        folders.sort_by(|a, b| (&a.0, a.1).cmp(&(&b.0, b.1)));
        folders.truncate(256);
        folders
            .into_iter()
            .map(|(.., folder)| FolderChoice {
                folder_key: FolderKey::from_raw(i64::from(folder.key)),
                object_id: snapshot.text(folder.object).to_owned(),
                name: snapshot.text(folder.name).to_owned(),
            })
            .collect()
    }
}

#[cfg(test)]
mod freequency_discography_tests {
    use super::*;

    #[derive(serde::Deserialize)]
    struct Filters {
        #[serde(deserialize_with = "deserialize_artist_release_filters")]
        values: Option<[String; ARTIST_RELEASE_GROUPS]>,
    }

    #[test]
    fn old_release_search_terms_follow_the_new_group_order() {
        let old = (0..10).map(|index| index.to_string()).collect::<Vec<_>>();
        let decoded: Filters =
            serde_json::from_value(serde_json::json!({"values": old})).unwrap();
        let converted = decoded.values.unwrap();
        assert_eq!(converted[DiscographyCategory::Live.index()], "3");
        assert_eq!(converted[DiscographyCategory::Ep.index()], "1");
        assert_eq!(converted[DiscographyCategory::BSides.index()], "");
        assert_eq!(converted[APPEARS_ON_GROUP], "9");
        let decoded: Filters =
            serde_json::from_value(serde_json::json!({"values": converted})).unwrap();
        assert_eq!(decoded.values.unwrap(), converted);
    }

    #[test]
    fn presentation_group_indices_are_unique_and_storage_codes_unchanged() {
        assert_eq!(AlbumReleaseClass::Ep.code(), 1);
        assert_eq!(AlbumReleaseClass::Live.code(), 3);
        for (index, category) in DiscographyCategory::ALL.into_iter().enumerate() {
            assert_eq!(category.index(), index);
        }
        assert_eq!(DiscographyCategory::automatic(AlbumReleaseClass::Collection), DiscographyCategory::Compilation);
        assert_eq!(APPEARS_ON_GROUP, DiscographyCategory::COUNT);
    }
}
