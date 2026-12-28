//! Presence: what plays, shown outside Rufin while it is on: as Discord activity on desktop,
//! and in now playing files.

mod discord;
pub mod files;

use std::sync::Arc;

use playback::{CurrentMedia, TransportStatus, TransportView};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

// Public Application ID registered for FREEQUENCY in the Discord Developer Portal.
pub const DEFAULT_CLIENT_ID: &str = "1584666998837608570";
const UPSTREAM_CLIENT_ID: &str = "1505345384686419979";
pub const APP_ICON_ASSET: &str = "rufin";

const MAX_TEXT_LENGTH: usize = 127;
const MAX_URL_LENGTH: usize = 256;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum DisplayType {
    #[serde(rename = "artist")]
    Artist,
    #[serde(rename = "application", alias = "app")]
    Application,
    #[serde(rename = "song")]
    #[default]
    Track,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct Settings {
    #[serde(rename = "discord_presence_enabled")]
    pub enabled: bool,
    #[serde(rename = "discord_client_id")]
    pub client_id: String,
    #[serde(rename = "discord_display_type")]
    pub display_type: DisplayType,
    /// Migrate the former application-name default once, then keep the person's choice.
    #[serde(rename = "discord_status_v2", default)]
    pub status_v2: bool,
    #[serde(rename = "discord_show_covers")]
    pub show_covers: bool,
    #[serde(rename = "discord_show_logo")]
    pub show_logo: bool,
    /// Song and artist links: MusicBrainz when the track has its IDs, Last.fm otherwise.
    #[serde(rename = "discord_links")]
    pub links: bool,
    #[serde(rename = "discord_show_paused")]
    pub show_paused: bool,
    #[serde(rename = "discord_show_as_listening")]
    pub show_as_listening: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            client_id: DEFAULT_CLIENT_ID.to_string(),
            display_type: DisplayType::Track,
            status_v2: true,
            show_covers: true,
            show_logo: true,
            links: true,
            show_paused: false,
            show_as_listening: true,
        }
    }
}

impl Settings {
    pub fn sanitize(&mut self) {
        if !self.status_v2 {
            if self.display_type == DisplayType::Application {
                self.display_type = DisplayType::Track;
            }
            self.status_v2 = true;
        }
        self.client_id = self.client_id.trim().to_string();
        if self.client_id.is_empty() || self.client_id == UPSTREAM_CLIENT_ID {
            self.client_id = DEFAULT_CLIENT_ID.to_string();
        }
    }
}

/// Shows playback outside Rufin: in now playing files, and through the platform's presence
/// sink, Discord IPC on desktop and none elsewhere. Each runs only while it is on.
pub(crate) fn follow(
    runtime: &tokio::runtime::Handle,
    settings: &crate::settings::SettingsFile,
    playback: &Arc<crate::playback::PlaybackOwner>,
    artwork: &crate::artwork::Artwork,
) {
    follow_files(runtime, settings, playback, artwork);
    follow_discord(runtime, settings, playback);
}

/// The export supervisor watches only committed settings while disabled. The
/// playback subscription, worker and cover lookups belong to an active session.
fn follow_files(
    runtime: &tokio::runtime::Handle,
    settings: &crate::settings::SettingsFile,
    playback: &Arc<crate::playback::PlaybackOwner>,
    artwork: &crate::artwork::Artwork,
) {
    let mut committed = settings.changes();
    let playback = Arc::downgrade(playback);
    let artwork = artwork.clone();
    let runtime_handle = runtime.clone();
    // Serialize file operations across sessions, including an old blocking
    // operation that has already begun when the destination changes.
    let writes = Arc::new(tokio::sync::Mutex::new(()));
    runtime.spawn(async move {
        let mut running: Option<RunningFiles> = None;
        loop {
            let stored = Arc::clone(&committed.borrow_and_update());
            let desired = stored.ui.now_playing_files.active()
                .then(|| (stored.ui.now_playing_files.clone(), stored.ui.artwork_policy()));
            if running.as_ref().map(|session| &session.config) != desired.as_ref() {
                drop(running.take());
                if let Some(config) = desired {
                    let Some(playback) = playback.upgrade() else {
                        return;
                    };
                    running = Some(RunningFiles::start(
                        &runtime_handle, &playback, &artwork, Arc::clone(&writes), config,
                    ));
                }
            }
            if playback.strong_count() == 0 || committed.changed().await.is_err() {
                return;
            }
        }
    });
}

struct RunningFiles {
    config: (files::Settings, crate::artwork::ExternalPolicy),
    writer: Arc<files::Writer>,
    observer: tokio::task::AbortHandle,
}

impl RunningFiles {
    fn start(
        runtime: &tokio::runtime::Handle,
        playback: &Arc<crate::playback::PlaybackOwner>,
        artwork: &crate::artwork::Artwork,
        writes: Arc<tokio::sync::Mutex<()>>,
        config: (files::Settings, crate::artwork::ExternalPolicy),
    ) -> Self {
        let writer = Arc::new(files::Writer::new(artwork.clone(), runtime, writes));
        let mut updates = playback.updates.subscribe();
        writer.show(&config.0, config.1.clone(), playback.current_projection().as_ref());
        let observed = Arc::clone(&writer);
        let (settings, external) = config.clone();
        let observer = runtime.spawn(async move {
            while let Ok(projection) = updates.recv().await {
                observed.show(&settings, external.clone(), projection.as_ref());
            }
        }).abort_handle();
        Self { config, writer, observer }
    }
}

impl Drop for RunningFiles {
    fn drop(&mut self) {
        // Revocation also invalidates queued jobs even if the observer still
        // holds the writer until cancellation is processed by the runtime.
        self.writer.revoke();
        self.observer.abort();
    }
}

fn follow_discord(
    runtime: &tokio::runtime::Handle,
    settings: &crate::settings::SettingsFile,
    playback: &Arc<crate::playback::PlaybackOwner>,
) {
    if !discord::SUPPORTED {
        return;
    }
    let shown = |stored: &crate::settings::StoredSettings| {
        stored.ui.rich_presence.enabled
            && !stored.ui.rich_presence.client_id.is_empty()
            && !stored.ui.no_third_parties()
    };
    let mut running = shown(&settings.load()).then(|| Running::start(runtime, settings, playback));
    let (handle, file) = (runtime.clone(), settings.clone());
    crate::settings::follow(
        runtime,
        settings,
        Arc::downgrade(playback),
        move |playback, previous, current| {
            let (before, after) = (&previous.ui, &current.ui);
            if before.rich_presence != after.rich_presence
                || before.no_third_parties() != after.no_third_parties()
                || before.lookup_policy() != after.lookup_policy()
                || before.artwork_policy() != after.artwork_policy()
            {
                match (shown(current), &running) {
                    (true, Some(running)) => running
                        .sink
                        .settings_changed(playback.current_projection().as_ref()),
                    (true, None) => running = Some(Running::start(&handle, &file, &playback)),
                    (false, _) => running.take().into_iter().for_each(Running::stop),
                }
            }
            std::future::ready(())
        },
    );
}

/// The presence sink while presence is on, and the task that shows playback through it.
struct Running {
    sink: Arc<discord::Discord>,
    observer: tokio::task::AbortHandle,
    runtime: tokio::runtime::Handle,
}

impl Running {
    fn start(
        runtime: &tokio::runtime::Handle,
        settings: &crate::settings::SettingsFile,
        playback: &Arc<crate::playback::PlaybackOwner>,
    ) -> Self {
        let sink = Arc::new(discord::Discord::new(settings.clone()));
        let mut updates = playback.updates.subscribe();
        sink.settings_changed(playback.current_projection().as_ref());
        let observer = Arc::downgrade(&sink);
        let observer = runtime
            .spawn(async move {
                while let Ok(projection) = updates.recv().await {
                    let Some(sink) = observer.upgrade() else {
                        return;
                    };
                    sink.observe(projection.as_ref());
                    // Presence stopped meanwhile: the sink's threads end off the runtime.
                    if let Some(sink) = Arc::into_inner(sink) {
                        tokio::task::spawn_blocking(move || drop(sink));
                        return;
                    }
                }
            })
            .abort_handle();
        Self {
            sink,
            observer,
            runtime: runtime.clone(),
        }
    }

    /// Clears the activity and ends the sink's threads, which waits for them.
    fn stop(self) {
        self.observer.abort();
        let sink = self.sink;
        self.runtime.spawn_blocking(move || drop(sink));
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlaybackState {
    Playing,
    Paused,
}

#[derive(Clone)]
pub struct Activity {
    settings: Settings,
    media: Arc<CurrentMedia>,
    playback_state: PlaybackState,
    playback_rate: f64,
    started_at_millis: Option<u64>,
    ended_at_millis: Option<u64>,
    pub large_image: String,
}

impl Activity {
    pub fn client_id(&self) -> &str {
        &self.settings.client_id
    }

    pub fn json(&self) -> Value {
        activity_json(self)
    }

    pub fn new(
        settings: &Settings,
        view: &TransportView,
        now_millis: u64,
        large_image: String,
    ) -> Option<Self> {
        let playback_state = visible_playback_state(settings, view.state)?;
        let media = Arc::new(view.current.as_ref()?.clone());
        media.id.run?;
        let duration_millis = view.duration_millis;
        let elapsed_millis = (view.position_millis as f64 / view.playback_rate) as u64;
        let duration_millis = (duration_millis as f64 / view.playback_rate) as u64;
        let untimed_radio = media.live.as_ref().is_some_and(|live| !live.timed);
        let started_at_millis = match playback_state {
            PlaybackState::Playing if !untimed_radio => Some(now_millis.saturating_sub(elapsed_millis)),
            _ => None,
        };
        Some(Self {
            settings: settings.clone(),
            media,
            playback_state,
            playback_rate: view.playback_rate,
            started_at_millis,
            ended_at_millis: started_at_millis.and_then(|started| {
                (duration_millis > 0).then(|| started.saturating_add(duration_millis))
            }),
            large_image,
        })
    }

    pub fn matches(&self, view: &TransportView) -> bool {
        Some(self.playback_state) == visible_playback_state(&self.settings, view.state)
            && self.playback_rate == view.playback_rate
            && view
                .current
                .as_ref()
                .is_some_and(|media| media == self.media.as_ref())
    }
}

pub fn visible_playback_state(
    settings: &Settings,
    state: TransportStatus,
) -> Option<PlaybackState> {
    if !settings.enabled {
        return None;
    }
    Some(match state {
        TransportStatus::Playing | TransportStatus::Buffering => PlaybackState::Playing,
        TransportStatus::Paused if settings.show_paused => PlaybackState::Paused,
        TransportStatus::Stopped
        | TransportStatus::Resolving
        | TransportStatus::Paused
        | TransportStatus::Failed => return None,
    })
}

fn activity_json(activity: &Activity) -> Value {
    let track = &activity.media;
    let metadata = &track.row.track.metadata;
    let unannounced = track.live.as_ref().is_some_and(|live| !live.announced);
    let details = if unannounced {
        track.live.as_ref().map_or(metadata.title.as_str(), |live| live.station.as_str())
    } else {
        metadata.title.as_str()
    };
    let (playback_asset, playback_label) = match activity.playback_state {
        PlaybackState::Playing => ("playing", localization::tr("Playing")),
        PlaybackState::Paused => ("paused", localization::tr("Paused")),
    };
    let covered = activity.large_image != APP_ICON_ASSET;
    // Never request an additional, unregistered logo asset: the existing application icon
    // remains the fallback and becomes the secondary image when cover art is available.
    let branded = covered && activity.settings.show_logo;
    let small_image = if branded { APP_ICON_ASSET } else { playback_asset };
    let small_text = if branded {
        format!("FREEQUENCY · {playback_label}")
    } else {
        playback_label
    };
    let mut value = json!({
        "details": discord_text(details, "FREEQUENCY"),
        "assets": {
            "large_image": activity.large_image,
            "small_image": small_image,
            "small_text": discord_text(&small_text, "FREEQUENCY"),
        },
        "timestamps": {},
        "instance": false,
        "status_display_type": status_display_type(activity.settings.display_type),
        "type": if activity.settings.show_as_listening { 2 } else { 0 },
    });
    // A track by no one leaves its artist out, and one on no album its cover's caption.
    if unannounced {
        value["state"] = json!(localization::tr("Live radio"));
    } else if !metadata.artist.trim().is_empty() {
        value["state"] = json!(discord_text(&metadata.artist, ""));
    }
    if !metadata.album.trim().is_empty() {
        value["assets"]["large_text"] = json!(discord_text(&metadata.album, ""));
    }
    if let Some(start) = activity.started_at_millis {
        value["timestamps"]["start"] = json!(start / 1_000);
    }
    if let Some(end) = activity.ended_at_millis {
        value["timestamps"]["end"] = json!(end / 1_000);
    }
    let (details_url, state_url) = activity_urls(activity);
    if let Some(details_url) = details_url {
        value["details_url"] = json!(details_url);
    }
    if let Some(state_url) = state_url {
        value["state_url"] = json!(state_url);
    }
    value
}

const fn status_display_type(display_type: DisplayType) -> u8 {
    match display_type {
        DisplayType::Application => 0,
        DisplayType::Artist => 1,
        DisplayType::Track => 2,
    }
}

fn activity_urls(activity: &Activity) -> (Option<String>, Option<String>) {
    let track = &activity.media;
    let track_artist = track.row.track.metadata.artist.trim();
    let album_artist = activity
        .media
        .row
        .track
        .metadata
        .album_display_artist
        .as_deref()
        .map(str::trim)
        .filter(|artist| !artist.is_empty())
        .unwrap_or(track_artist);
    if !activity.settings.links || track.live.as_ref().is_some_and(|live| !live.announced) {
        return (None, None);
    }
    let metadata = &track.row.track.metadata;
    let details = metadata
        .musicbrainz_release_track_id
        .as_deref()
        .and_then(|id| musicbrainz_url("track", id))
        .or_else(|| {
            metadata
                .musicbrainz_recording_id
                .as_deref()
                .and_then(|id| musicbrainz_url("recording", id))
        })
        // A radio station's album text is the station.
        .or_else(|| {
            let album = if track.live.is_some() {
                ""
            } else {
                &metadata.album
            };
            lastfm_track_url(album_artist, album, &metadata.title)
        });
    let state = metadata
        .primary_artist_musicbrainz_id
        .as_deref()
        .and_then(|id| musicbrainz_url("artist", id))
        .or_else(|| lastfm_artist_url(track_artist));
    (details, state)
}

fn lastfm_artist_url(artist: &str) -> Option<String> {
    let artist = artist.trim();
    (!artist.is_empty()).then(|| format!("https://www.last.fm/music/{}", encode_segment(artist)))
}

fn lastfm_track_url(artist: &str, album: &str, title: &str) -> Option<String> {
    let artist = artist.trim();
    let title = title.trim();
    if artist.is_empty() || title.is_empty() {
        return None;
    }
    let album = if album.trim().is_empty() { "_" } else { album };
    let url = format!(
        "https://www.last.fm/music/{}/{}/{}",
        encode_segment(artist),
        encode_segment(album),
        encode_segment(title)
    );
    (url.len() <= MAX_URL_LENGTH).then_some(url)
}

fn musicbrainz_url(entity: &str, id: &str) -> Option<String> {
    let id = id.trim();
    if id.is_empty() {
        return None;
    }
    Some(format!(
        "https://musicbrainz.org/{entity}/{}",
        encode_segment(id)
    ))
}

fn discord_text(value: &str, fallback: &str) -> String {
    let text = if value.trim().is_empty() {
        fallback
    } else {
        value.trim()
    };
    let mut text = text.chars().take(MAX_TEXT_LENGTH).collect::<String>();
    if text.chars().count() < 2 {
        text.push(' ');
    }
    text
}

fn encode_segment(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(char::from(*byte));
            }
            b' ' => encoded.push_str("%20"),
            byte => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
}

#[cfg(test)]
mod freequency_client_id_tests {
    use super::{DEFAULT_CLIENT_ID, DisplayType, Settings, UPSTREAM_CLIENT_ID};

    #[test]
    fn upgrades_old_status_once_and_preserves_the_new_choice() {
        let mut settings: Settings = serde_json::from_value(serde_json::json!({
            "discord_display_type": "application"
        })).unwrap();
        assert!(!settings.status_v2);
        settings.sanitize();
        assert_eq!(settings.display_type, DisplayType::Track);
        assert!(settings.show_covers && settings.show_logo);
        settings.display_type = DisplayType::Application;
        let mut saved: Settings = serde_json::from_value(serde_json::to_value(settings).unwrap()).unwrap();
        saved.sanitize();
        assert_eq!(saved.display_type, DisplayType::Application);
        let mut artist: Settings = serde_json::from_value(serde_json::json!({
            "discord_display_type": "artist"
        })).unwrap();
        artist.sanitize();
        assert_eq!(artist.display_type, DisplayType::Artist);
    }

    #[test]
    fn new_settings_use_freequency_id() {
        let settings = Settings::default();
        assert_eq!(settings.client_id, DEFAULT_CLIENT_ID);
        assert!(!settings.enabled);
    }

    #[test]
    fn migrates_empty_and_upstream_ids_but_keeps_custom_ids() {
        for old in ["", UPSTREAM_CLIENT_ID, "  "] {
            let mut settings = Settings {
                client_id: old.to_string(),
                ..Settings::default()
            };
            settings.sanitize();
            assert_eq!(settings.client_id, DEFAULT_CLIENT_ID);
        }
        let mut custom = Settings {
            client_id: "123456789012345678".to_string(),
            ..Settings::default()
        };
        custom.sanitize();
        assert_eq!(custom.client_id, "123456789012345678");
    }
}
