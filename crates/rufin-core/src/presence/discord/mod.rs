mod cover;
mod ipc;

pub(super) use ipc::SUPPORTED;

use parking_lot::Mutex;
use std::collections::VecDeque;
use std::sync::{
    Arc, Weak,
    mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError, sync_channel},
};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use playback::{PlaybackProjection, TransportView};
use tracing::debug;

use super::{APP_ICON_ASSET, Activity, Settings, visible_playback_state};
use crate::settings::SettingsFile;

pub(crate) struct LatestSender<T> {
    value: Arc<Mutex<Option<T>>>,
    wake: SyncSender<()>,
}

impl<T> LatestSender<T> {
    fn publish(&self, value: T) {
        let mut latest = self.value.lock();
        *latest = Some(value);
        drop(latest);
        if let Err(TrySendError::Disconnected(())) = self.wake.try_send(()) {
            self.clear();
        }
    }

    fn clear(&self) {
        *self.value.lock() = None;
    }
}

pub(crate) struct LatestReceiver<T> {
    value: Arc<Mutex<Option<T>>>,
    wake: Receiver<()>,
}

impl<T> LatestReceiver<T> {
    fn recv(&self) -> Option<T> {
        loop {
            self.wake.recv().ok()?;
            if let Some(value) = self.take() {
                return Some(value);
            }
        }
    }

    fn recv_timeout(&self, delay: Duration) -> Result<T, RecvTimeoutError> {
        loop {
            self.wake.recv_timeout(delay)?;
            if let Some(value) = self.take() {
                return Ok(value);
            }
        }
    }

    fn take(&self) -> Option<T> {
        self.value.lock().take()
    }
}

fn latest_slot<T>() -> (LatestSender<T>, LatestReceiver<T>) {
    let value = Arc::new(Mutex::new(None));
    let (wake, receiver) = sync_channel(1);
    (
        LatestSender {
            value: Arc::clone(&value),
            wake,
        },
        LatestReceiver {
            value,
            wake: receiver,
        },
    )
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ArtworkKey {
    cover: Cover,
    /// The picture shown until the cover is found, and when none is: a radio station's own.
    fallback: Option<String>,
    lookups: metadata_lookup::LookupPolicy,
}

/// What a cover is looked up by.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Cover {
    Album(library::AlbumCover),
    /// A song a radio stream announced: Discord shows the cover Rufin shows for it.
    Song {
        artist: String,
        title: String,
    },
}

pub(crate) struct ArtworkRequest {
    revision: u64,
    key: ArtworkKey,
    queued_at: Instant,
    owner: Weak<Inner>,
}

impl ArtworkRequest {
    pub fn queued_for(&self) -> Duration {
        self.queued_at.elapsed()
    }

    pub fn still_allowed(&self) -> bool {
        self.owner.upgrade().is_some_and(|owner| {
            let stored = owner.settings.load();
            stored.ui.rich_presence.enabled
                && stored.ui.rich_presence.show_covers
                && stored.ui.allows_external_metadata_lookup()
                && stored.ui.lookup_policy() == self.key.lookups
                && matches!(&owner.state.lock().artwork,
                    ArtworkState::Pending { revision, key }
                        if *revision == self.revision && key == &self.key)
        })
    }

    pub fn complete(self, result: Result<Option<String>, String>) {
        if self.still_allowed() && let Some(owner) = self.owner.upgrade() {
            owner.complete_artwork(self.revision, &self.key, result);
        }
    }
}

pub(crate) struct ArtworkRequests {
    receiver: LatestReceiver<ArtworkRequest>,
}

impl ArtworkRequests {
    pub fn recv(&self) -> Option<ArtworkRequest> {
        self.receiver.recv()
    }
}

pub(super) struct Discord {
    inner: Arc<Inner>,
    settings: SettingsFile,
}

struct Inner {
    state: Mutex<State>,
    artwork: LatestSender<ArtworkRequest>,
    settings: SettingsFile,
}

#[derive(Default)]
struct State {
    activity: Option<Arc<Activity>>,
    artwork: ArtworkState,
    next_artwork_revision: u64,
    recent_artwork: VecDeque<CachedCover>,
    worker: Option<ipc::Worker>,
}

#[derive(Default)]
enum ArtworkState {
    #[default]
    Empty,
    Pending {
        revision: u64,
        key: ArtworkKey,
    },
    Ready {
        key: ArtworkKey,
        url: Option<String>,
    },
}

/// Small in-memory URL cache: no image bytes, no persistent history.
const COVER_CACHE_LIMIT: usize = 32;
const FOUND_TTL: Duration = Duration::from_secs(2 * 60 * 60);
const MISSING_TTL: Duration = Duration::from_secs(5 * 60);

struct CachedCover {
    key: ArtworkKey,
    url: Option<String>,
    saved: Instant,
}

impl CachedCover {
    fn fresh(&self) -> bool {
        self.saved.elapsed() < if self.url.is_some() { FOUND_TTL } else { MISSING_TTL }
    }
}

/// The presence settings and the cover providers, as committed.
struct Committed {
    settings: Settings,
    lookups: metadata_lookup::LookupPolicy,
    allow_covers: bool,
    allow_station_logo: bool,
}

impl Discord {
    pub(super) fn new(settings: SettingsFile) -> Self {
        let (artwork, receiver) = latest_slot();
        let inner = Arc::new(Inner {
            state: Mutex::new(State::default()),
            artwork,
            settings: settings.clone(),
        });
        cover::start(ArtworkRequests { receiver });
        Self { inner, settings }
    }

    fn committed(&self) -> Committed {
        let stored = self.settings.load();
        let mut settings = stored.ui.rich_presence.clone();
        settings.enabled &= !stored.ui.no_third_parties();
        let policy = stored.ui.artwork_policy();
        Committed {
            allow_covers: settings.enabled && settings.show_covers && policy.allow_network,
            allow_station_logo: settings.enabled && settings.show_covers
                && (policy.allow_network || policy.allow_station_logos_network),
            settings,
            lookups: stored.ui.lookup_policy(),
        }
    }

    /// The presence settings changed.
    pub(super) fn settings_changed(&self, projection: Option<&PlaybackProjection>) {
        let mut state = self.inner.state.lock();
        let transport = projection.map(PlaybackProjection::reporting_transport);
        self.refresh(
            &mut state,
            &self.committed(),
            transport.as_ref(),
            unix_now_millis(),
        );
    }

    pub(super) fn observe(&self, projection: Option<&PlaybackProjection>) {
        let transport = projection.map(PlaybackProjection::reporting_transport);
        let view = transport.as_ref();
        let committed = self.committed();
        let mut state = self.inner.state.lock();
        if state.matches(&committed.settings, view)
            && transport.as_ref().is_none_or(|transport| {
                projection.is_none_or(|projection| {
                    transport.position_millis == projection.view.transport.position_millis
                })
            })
        {
            return;
        }
        self.refresh(&mut state, &committed, view, unix_now_millis());
    }

    fn refresh(
        &self,
        state: &mut State,
        committed: &Committed,
        view: Option<&TransportView>,
        now_millis: u64,
    ) {
        let Some(view) = view else {
            self.clear(state);
            return;
        };
        let Some(mut activity) = Activity::new(
            &committed.settings,
            view,
            now_millis,
            APP_ICON_ASSET.to_string(),
        ) else {
            self.clear(state);
            return;
        };
        activity.large_image = self.artwork_image(state, committed, view);
        let activity = Arc::new(activity);
        state.activity = Some(Arc::clone(&activity));
        // Send the new track immediately instead of leaving an old track visible while
        // MusicBrainz responds. A matching cover result updates this activity later.
        state.publish(Some(activity));
    }

    fn clear(&self, state: &mut State) {
        if matches!(state.artwork, ArtworkState::Pending { .. }) {
            state.artwork = ArtworkState::Empty;
        }
        self.inner.artwork.clear();
        if state.activity.take().is_some() {
            state.publish(None);
        }
    }

    fn artwork_image(
        &self,
        state: &mut State,
        committed: &Committed,
        view: &TransportView,
    ) -> String {
        // Only curated logos can be shared; never publish private source image URLs.
        let station = committed.allow_station_logo.then(|| station_picture(view)).flatten();
        let key = committed.allow_covers.then(|| {
            ArtworkKey::from_view(view, &committed.lookups, station.clone())
        }).flatten();
        let Some(key) = key else {
            state.artwork = ArtworkState::Empty;
            self.inner.artwork.clear();
            return station.unwrap_or_else(|| APP_ICON_ASSET.to_string());
        };
        let shown = |url: Option<String>| {
            url.or_else(|| station.clone())
                .unwrap_or_else(|| APP_ICON_ASSET.to_string())
        };
        match &state.artwork {
            ArtworkState::Pending { key: pending, .. } if pending == &key => {
                return shown(None);
            }
            ArtworkState::Ready { key: ready, url } if ready == &key => {
                return shown(url.clone());
            }
            ArtworkState::Empty | ArtworkState::Pending { .. } | ArtworkState::Ready { .. } => {}
        }

        // A short bounded cache avoids repeating lookups while switching albums or radio songs.
        if let Some(url) = state.cached_artwork(&key) {
            self.inner.artwork.clear();
            state.artwork = ArtworkState::Ready { key, url: url.clone() };
            return shown(url);
        }
        state.next_artwork_revision = state.next_artwork_revision.wrapping_add(1);
        let revision = state.next_artwork_revision;
        state.artwork = ArtworkState::Pending {
            revision,
            key: key.clone(),
        };
        self.inner.artwork.publish(ArtworkRequest {
            revision,
            key,
            queued_at: Instant::now(),
            owner: Arc::downgrade(&self.inner),
        });
        shown(None)
    }
}

impl State {
    fn matches(&self, settings: &Settings, view: Option<&TransportView>) -> bool {
        match (&self.activity, view) {
            (None, None) => true,
            (Some(_), None) => false,
            (None, Some(view)) => {
                visible_playback_state(settings, view.state).is_none()
                    || view
                        .current
                        .as_ref()
                        .and_then(|media| media.id.run)
                        .is_none()
            }
            (Some(activity), Some(view)) => activity.settings == *settings && activity.matches(view),
        }
    }

    fn cached_artwork(&mut self, key: &ArtworkKey) -> Option<Option<String>> {
        self.recent_artwork.retain(CachedCover::fresh);
        let index = self.recent_artwork.iter().position(|entry| &entry.key == key)?;
        let entry = self.recent_artwork.remove(index)?;
        let url = entry.url.clone();
        self.recent_artwork.push_back(entry);
        Some(url)
    }

    fn remember_artwork(&mut self, key: &ArtworkKey, url: Option<String>) {
        self.recent_artwork.retain(|entry| &entry.key != key && entry.fresh());
        while self.recent_artwork.len() >= COVER_CACHE_LIMIT {
            self.recent_artwork.pop_front();
        }
        self.recent_artwork.push_back(CachedCover {
            key: key.clone(),
            url,
            saved: Instant::now(),
        });
    }

    fn publish(&mut self, activity: Option<Arc<Activity>>) {
        match activity {
            Some(activity) => self
                .worker
                .get_or_insert_with(ipc::Worker::new)
                .publish(Some(activity)),
            None => {
                if let Some(worker) = &self.worker {
                    worker.publish(None);
                }
            }
        }
    }

    fn complete_artwork(
        &mut self,
        revision: u64,
        key: &ArtworkKey,
        result: Result<Option<String>, String>,
    ) -> Option<Arc<Activity>> {
        if !matches!(
            &self.artwork,
            ArtworkState::Pending { revision: pending, key: pending_key }
                if *pending == revision && pending_key == key
        ) {
            return None;
        }
        let url = match result {
            Ok(url) => url,
            Err(error) => {
                debug!(%error, "rich-presence artwork lookup failed");
                None
            }
        };
        self.remember_artwork(key, url.clone());
        self.artwork = ArtworkState::Ready {
            key: key.clone(),
            url: url.clone(),
        };
        let image = url
            .or_else(|| key.fallback.clone())
            .unwrap_or_else(|| APP_ICON_ASSET.to_string());
        let activity = self.activity.as_mut()?;
        Arc::make_mut(activity).large_image = image;
        Some(Arc::clone(activity))
    }
}

/// The public picture of the radio station that plays.
fn station_picture(view: &TransportView) -> Option<String> {
    let media = view.current.as_ref().filter(|media| media.live.is_some())?;
    let stream = library::station_stream(&media.id.media_uri)?;
    crate::stations::public_station_logo(&stream)
}

impl ArtworkKey {
    fn from_view(
        view: &TransportView,
        lookups: &metadata_lookup::LookupPolicy,
        fallback: Option<String>,
    ) -> Option<Self> {
        if !lookups.covers.iter().any(|id| id == metadata_lookup::MUSICBRAINZ) {
            return None;
        }
        let track = &view.current.as_ref()?;
        if let Some(live) = &track.live {
            let metadata = &track.row.track.metadata;
            // A cover is looked up by the song's artist and title.
            let announced = live.announced
                && !metadata.artist.trim().is_empty()
                && !metadata.title.trim().is_empty();
            return announced.then(|| Self {
                cover: Cover::Song {
                    artist: metadata.artist.clone(),
                    title: metadata.title.clone(),
                },
                fallback,
                lookups: lookups.clone(),
            });
        }
        let album_artist = track
            .row
            .track
            .metadata
            .album_display_artist
            .as_deref()
            .filter(|artist| !artist.trim().is_empty())
            .unwrap_or(&track.row.track.metadata.artist);
        Some(Self {
            cover: Cover::Album(library::AlbumCover::new(
                album_artist,
                &track.row.track.metadata.album,
                track
                    .row
                    .track
                    .metadata
                    .musicbrainz_release_group_id
                    .as_deref(),
                track.row.track.metadata.musicbrainz_album_id.as_deref(),
            )?),
            fallback: None,
            lookups: lookups.clone(),
        })
    }
}

impl Inner {
    fn complete_artwork(
        &self,
        revision: u64,
        key: &ArtworkKey,
        result: Result<Option<String>, String>,
    ) {
        let mut state = self.state.lock();
        let stored = self.settings.load();
        if !stored.ui.rich_presence.enabled
            || !stored.ui.rich_presence.show_covers
            || !stored.ui.allows_external_metadata_lookup()
            || stored.ui.lookup_policy() != key.lookups
        {
            return;
        }
        if let Some(activity) = state.complete_artwork(revision, key, result) {
            state.publish(Some(activity));
        }
    }
}

fn unix_now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(u128::from(u64::MAX)) as u64)
        .unwrap_or_default()
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::Arc;

    use playback::{
        ControlsView, CurrentMedia, CurrentMediaId, PlaybackView, QueueProvenance, QueueRepeatMode,
        QueueRow, QueueSummaryView, RunId, TrackReference, TransportStatus, TransportView,
    };

    #[test]
    fn cover_cache_is_bounded_and_scoped_to_the_album_and_policy() {
        use super::{ArtworkKey, State, COVER_CACHE_LIMIT};
        let policy = metadata_lookup::LookupPolicy {
            covers: vec![metadata_lookup::MUSICBRAINZ.into()],
            ..Default::default()
        };
        let key_for = |n: usize| {
            let view = test_view(n as u64, &format!("Album {n}"), TransportStatus::Playing, 0);
            ArtworkKey::from_view(&view.transport, &policy, None).unwrap()
        };
        let mut state = State::default();
        for n in 0..=COVER_CACHE_LIMIT {
            state.remember_artwork(&key_for(n), Some(format!("https://example.invalid/{n}")));
        }
        assert_eq!(state.recent_artwork.len(), COVER_CACHE_LIMIT);
        assert_eq!(state.cached_artwork(&key_for(0)), None);
        assert_eq!(state.cached_artwork(&key_for(COVER_CACHE_LIMIT)),
            Some(Some(format!("https://example.invalid/{COVER_CACHE_LIMIT}"))));
        let missing = key_for(COVER_CACHE_LIMIT + 1);
        state.remember_artwork(&missing, None);
        assert_eq!(state.cached_artwork(&missing), Some(None));
        let view = test_view(1, "Album", TransportStatus::Playing, 0);
        assert!(ArtworkKey::from_view(&view.transport, &Default::default(), None).is_none());
    }

    #[test]
    fn stale_cover_cannot_replace_the_current_track() {
        use super::{ArtworkKey, ArtworkState, State};
        let policy = metadata_lookup::LookupPolicy {
            covers: vec![metadata_lookup::MUSICBRAINZ.into()],
            ..Default::default()
        };
        let view = test_view(2, "New album", TransportStatus::Playing, 0);
        let key = ArtworkKey::from_view(&view.transport, &policy, None).unwrap();
        let mut state = State {
            artwork: ArtworkState::Pending { revision: 2, key: key.clone() },
            ..Default::default()
        };
        assert!(state.complete_artwork(1, &key, Ok(Some("old".into()))).is_none());
        assert!(matches!(state.artwork, ArtworkState::Pending { revision: 2, .. }));
        assert!(state.recent_artwork.is_empty());
    }

    pub(crate) fn test_view(
        run: u64,
        album: &str,
        state: TransportStatus,
        position_millis: u64,
    ) -> PlaybackView {
        let media_uri =
            library::source_entity_uri(&library::SourceId::new("source"), "track", "track");
        let current = CurrentMedia {
            live: None,
            stream: None,
            id: CurrentMediaId {
                run: Some(RunId::new(run)),
                media_uri,
            },
            row: Arc::new(QueueRow {
                occurrence_id: None,
                position: 0,
                provenance: QueueProvenance::Manual,
                track: {
                    let reference = TrackReference {
                        media_uri: library::source_entity_uri(
                            &library::SourceId::new("source"),
                            "track",
                            "track",
                        ),
                        artwork_binding: None,
                        metadata: library::TrackMetadata {
                            audio_properties: Default::default(),
                            title: "Track".to_string(),
                            artist: "Artist".to_string(),
                            album: album.to_string(),
                            album_display_artist: Some("Album Artist".to_string()),
                            duration_millis: 42_500,
                            disc_number: 1,
                            track_number: 1,
                            year: Some(2026),
                            release_date: None,
                            source_format: None,
                            musicbrainz_recording_id: Some("recording-id".to_string()),
                            musicbrainz_release_track_id: Some("track-id".to_string()),
                            musicbrainz_album_id: Some("album-id".to_string()),
                            musicbrainz_release_group_id: Some("release-group-id".to_string()),
                            primary_artist_musicbrainz_id: Some("artist-id".to_string()),
                            ..Default::default()
                        },
                    };
                    library::TrackView {
                        track_key: library::TrackKey::from_raw(1),
                        source_key: None,
                        source_id: None,
                        object_id: None,
                        media_uri: reference.media_uri,
                        metadata: reference.metadata,
                        artwork_binding: reference.artwork_binding,
                        state: Default::default(),
                        access: Default::default(),
                        links: Default::default(),
                    }
                },
            }),
        };
        PlaybackView {
            queue_loading: false,
            queue_window: Vec::new(),
            queue: QueueSummaryView {
                revision: run,
                total: 1,
                current_index: Some(0),
                next_index: None,
                can_next: false,
            },
            transport: TransportView {
                current: Some(current),
                state,
                desired_playing: matches!(
                    state,
                    TransportStatus::Resolving
                        | TransportStatus::Buffering
                        | TransportStatus::Playing
                ),
                position_millis,
                position_observed_at_millis: 0,
                playback_rate: 1.0,
                duration_millis: 42_500,
                can_seek: true,
                buffering_percent: None,
                error: None,
            },
            controls: ControlsView {
                repeat_mode: QueueRepeatMode::Off,
                shuffle_enabled: false,
                auto_dj_enabled: false,
                volume: 1.0,
                muted: false,
                audio_output: None,
                playback_output: playback::PlaybackOutput::Local,
                sleep_timer: None,
                output_setup: None,
            },
        }
    }
}
