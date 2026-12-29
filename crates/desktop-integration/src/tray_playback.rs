//! Windows quick menu: only the bounded presentation of the existing playback
//! projection. No files, cover fetches, external lookups, or extra audio engine.
use playback::{CurrentMedia, PlaybackView, TransportStatus};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrayPlayback {
    pub summary: String,
    pub playing: bool,
    pub live: bool,
    pub favorite: Option<bool>,
    // Outer None: unavailable (private, radio, empty); inner None: unrated.
    pub rating: Option<Option<u8>>,
    pub volume_percent: Option<u8>,
    pub muted: bool,
}

fn active_media(player: &PlaybackView) -> Option<&CurrentMedia> {
    match player.transport.effective_state() {
        TransportStatus::Stopped | TransportStatus::Failed => None,
        _ => player.transport.current.as_ref(),
    }
}

/// Remove control characters (including tabs which Windows menus interpret as
/// shortcut labels), normalize whitespace and keep untrusted tags bounded.
pub(crate) fn compact_text(value: &str, limit: usize) -> String {
    let clean: String = value
        .chars()
        .take(512)
        .map(|ch| if ch.is_control() { ' ' } else { ch })
        .collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = clean.chars();
    let mut result: String = chars.by_ref().take(limit).collect();
    if chars.next().is_some() {
        result.push('…');
    }
    result
}

fn media_summary(media: &CurrentMedia) -> String {
    let metadata = &media.row.track.metadata;
    let mut parts = Vec::new();
    // Radio uses the station rather than a made-up album when it has no
    // announced song. For announcements the station belongs in the context.
    if let Some(live) = &media.live
        && !live.announced
    {
        let station = compact_text(&live.station, 72);
        return if station.is_empty() {
            localization::tr("Live radio")
        } else {
            station
        };
    }
    let album = media.live.as_ref().map_or(metadata.album.as_str(), |live| live.station.as_str());
    for part in [
        compact_text(&metadata.title, 40),
        compact_text(&metadata.artist, 28),
        compact_text(album, 28),
    ] {
        if !part.is_empty() && !parts.contains(&part) {
            parts.push(part);
        }
    }
    if parts.is_empty() {
        localization::tr("Unknown track")
    } else {
        parts.join(" · ")
    }
}

impl TrayPlayback {
    pub fn from_view(player: Option<&PlaybackView>, private: bool) -> Self {
        let current = player.and_then(active_media);
        let summary = if private {
            localization::tr("Private mode")
        } else {
            current.map_or_else(|| localization::tr("Nothing playing"), media_summary)
        };
        Self {
            summary,
            playing: player.is_some_and(|player| matches!(
                player.transport.effective_state(),
                TransportStatus::Resolving | TransportStatus::Buffering | TransportStatus::Playing
            )),
            live: !private && player.and_then(|player| player.transport.current.as_ref())
                .is_some_and(|media| media.live.is_some()),
            favorite: Self::favorite_target(player, private).map(|(_, favorite)| favorite),
            rating: Self::favorite_target(player, private).map(|_| {
                current
                    .and_then(|media| media.row.track.state.rating)
                    .and_then(|rating| u8::try_from(rating).ok())
                    .filter(|rating| (1..=10).contains(rating))
            }),
            volume_percent: player.and_then(|player| {
                let volume = player.controls.volume;
                volume.is_finite().then(|| (volume.clamp(0.0, 1.0) * 100.0).round() as u8)
            }),
            muted: player.is_some_and(|player| player.controls.muted),
        }
    }

    /// Full stars are 2, 4, 6, 8, 10 in the existing library scale.
    /// Half-star ratings already in the store remain accurately displayed.
    pub(crate) fn rating_label(rating: Option<u8>) -> String {
        let Some(rating) = rating else { return localization::tr("Rating") };
        let stars = if rating % 2 == 0 {
            (rating / 2).to_string()
        } else {
            format!("{}½", rating / 2)
        };
        format!("{}: {stars}/5", localization::tr("Rating"))
    }

    /// Use the same guard for the menu state and the eventual command. Radio
    /// favorite stations have their own identity; never mark announced songs.
    pub fn favorite_target(player: Option<&PlaybackView>, private: bool) -> Option<(&str, bool)> {
        if private {
            return None;
        }
        let media = active_media(player?)?;
        let track = &media.row.track;
        (media.live.is_none() && !track.media_uri.trim().is_empty())
            .then_some((track.media_uri.as_str(), track.state.favorite))
    }
}

/// Compact-panel identity, separate from its position. Private mode does not
/// carry a cover binding, artist, album or the previous track's identity.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrayPanelMedia {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub artwork_binding: Option<Vec<u8>>,
}

impl TrayPanelMedia {
    pub fn from_view(player: Option<&PlaybackView>, private: bool) -> Self {
        let empty = |title| Self {
            title: localization::tr(title),
            artist: String::new(),
            album: String::new(),
            artwork_binding: None,
        };
        if private {
            return empty("Private mode");
        }
        let Some(media) = player.and_then(active_media) else {
            return empty("Nothing playing");
        };
        let metadata = &media.row.track.metadata;
        let station = media.live.as_ref();
        let (title, artist, album) = if let Some(live) = station
            && !live.announced
        {
            (compact_text(&live.station, 120), String::new(), String::new())
        } else {
            (
                compact_text(&metadata.title, 120),
                compact_text(&metadata.artist, 100),
                compact_text(station.map_or(metadata.album.as_str(), |live| live.station.as_str()), 100),
            )
        };
        Self {
            title: if title.is_empty() {
                localization::tr(if station.is_some() { "Live radio" } else { "Unknown track" })
            } else {
                title
            },
            artist,
            album,
            artwork_binding: media.row.track.artwork_binding.clone(),
        }
    }
}

/// Seconds, not high-frequency animation frames. Radio has no seekable
/// duration in the panel, even when its feed gives the title of a song.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TrayPanelPosition {
    Hidden,
    Live,
    Timed { elapsed: u32, duration: u32 },
}

impl TrayPanelPosition {
    pub fn from_view(player: Option<&PlaybackView>, private: bool) -> Self {
        if private {
            return Self::Hidden;
        }
        let Some(player) = player else { return Self::Hidden };
        let Some(media) = active_media(player) else { return Self::Hidden };
        if media.live.is_some() {
            return Self::Live;
        }
        let duration = (player.transport.duration_millis / 1_000).min(u64::from(u32::MAX)) as u32;
        if duration == 0 {
            return Self::Hidden;
        }
        let elapsed = (player.transport.position_millis / 1_000).min(u64::from(duration)) as u32;
        Self::Timed { elapsed, duration }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use library::{QueueProvenance, QueueRow, TrackKey, TrackMetadata, TrackView};
    use playback::{ControlsView, CurrentMediaId, LiveStream, TransportView};
    use std::sync::Arc;

    fn view() -> PlaybackView {
        PlaybackView {
            queue_loading: false,
            queue: Default::default(),
            queue_window: Vec::new(),
            transport: TransportView {
                state: TransportStatus::Playing,
                desired_playing: true,
                current: Some(CurrentMedia {
                    stream: None,
                    live: None,
                    id: CurrentMediaId { run: None, media_uri: "test:track".into() },
                    row: Arc::new(QueueRow {
                        occurrence_id: None,
                        position: 0,
                        provenance: QueueProvenance::Manual,
                        track: TrackView {
                            track_key: TrackKey::from_raw(1),
                            source_key: None,
                            source_id: None,
                            object_id: None,
                            media_uri: "test:track".into(),
                            metadata: TrackMetadata {
                                title: "Music & words".into(),
                                artist: "Test artist".into(),
                                album: "Test album".into(),
                                ..Default::default()
                            },
                            state: Default::default(),
                            access: Default::default(),
                            links: Default::default(),
                            artwork_binding: None,
                        },
                    }),
                }),
                ..Default::default()
            },
            controls: ControlsView { volume: 0.699, ..Default::default() },
        }
    }

    #[test]
    fn freequency_tray_playback_private_clears_identity_and_favorite() {
        let mut playback = view();
        let normal = TrayPlayback::from_view(Some(&playback), false);
        assert_eq!(normal.summary, "Music & words · Test artist · Test album");
        assert_eq!(normal.favorite, Some(false));
        assert_eq!(normal.rating, Some(None));
        assert!(normal.playing);
        assert_eq!(normal.volume_percent, Some(70));
        assert_eq!(TrayPlayback::favorite_target(Some(&playback), false), Some(("test:track", false)));
        let private = TrayPlayback::from_view(Some(&playback), true);
        assert_eq!(private.summary, localization::tr("Private mode"));
        assert_eq!(private.favorite, None);
        assert_eq!(private.rating, None);
        assert!(TrayPlayback::favorite_target(Some(&playback), true).is_none());
        assert!(private.playing);
        playback.transport.position_millis = 999;
        assert_eq!(normal, TrayPlayback::from_view(Some(&playback), false));
        playback.transport.desired_playing = false;
        playback.controls.muted = true;
        let paused = TrayPlayback::from_view(Some(&playback), false);
        assert!(!paused.playing && paused.muted);
        assert_eq!(paused.summary, normal.summary);
    }

    #[test]
    fn freequency_tray_playback_radio_and_empty_state() {
        let mut playback = view();
        let live = LiveStream {
            station: "Station".into(),
            announced: false,
            also_titled: Vec::new(),
            also_credited: Vec::new(),
            codec: None,
            bitrate: None,
            timed: false,
        };
        playback.transport.current.as_mut().unwrap().live = Some(live);
        let radio = TrayPlayback::from_view(Some(&playback), false);
        assert_eq!(radio.summary, "Station");
        assert_eq!(radio.favorite, None);
        assert_eq!(radio.rating, None);
        playback.transport.current.as_mut().unwrap().live.as_mut().unwrap().announced = true;
        let announcement = TrayPlayback::from_view(Some(&playback), false);
        assert_eq!(announcement.summary, "Music & words · Test artist · Station");
        assert!(announcement.favorite.is_none());
        playback.transport.state = TransportStatus::Stopped;
        let stopped = TrayPlayback::from_view(Some(&playback), false);
        assert_eq!(stopped.summary, localization::tr("Nothing playing"));
        assert!(stopped.favorite.is_none());
        assert!(stopped.rating.is_none());
        let none = TrayPlayback::from_view(None, false);
        assert!(none.volume_percent.is_none());
        assert_eq!(none.summary, localization::tr("Nothing playing"));
        assert!(!none.playing);
    }

    #[test]
    fn freequency_tray_panel_hides_identity_artwork_and_position_in_private_mode() {
        let mut playback = view();
        Arc::make_mut(&mut playback.transport.current.as_mut().unwrap().row).track.artwork_binding = Some(vec![1, 2, 3]);
        playback.transport.duration_millis = 240_000;
        playback.transport.position_millis = 61_500;
        let media = TrayPanelMedia::from_view(Some(&playback), false);
        assert_eq!(media.title, "Music & words");
        assert_eq!(media.artist, "Test artist");
        assert_eq!(media.artwork_binding, Some(vec![1, 2, 3]));
        let position = TrayPanelPosition::from_view(Some(&playback), false);
        assert_eq!(position, TrayPanelPosition::Timed { elapsed: 61, duration: 240 });
        playback.transport.position_millis += 300;
        assert_eq!(position, TrayPanelPosition::from_view(Some(&playback), false));
        let private = TrayPanelMedia::from_view(Some(&playback), true);
        assert_eq!(private.title, localization::tr("Private mode"));
        assert!(private.artist.is_empty() && private.album.is_empty() && private.artwork_binding.is_none());
        assert_eq!(TrayPanelPosition::from_view(Some(&playback), true), TrayPanelPosition::Hidden);
        playback.transport.position_millis = 999_999;
        assert_eq!(TrayPanelPosition::from_view(Some(&playback), false), TrayPanelPosition::Timed { elapsed: 240, duration: 240 });
        playback.transport.state = TransportStatus::Stopped;
        assert_eq!(TrayPanelPosition::from_view(Some(&playback), false), TrayPanelPosition::Hidden);
        assert!(TrayPanelMedia::from_view(Some(&playback), false).artwork_binding.is_none());
    }

    #[test]
    fn freequency_tray_panel_radio_shows_station_without_fake_duration() {
        let mut playback = view();
        playback.transport.duration_millis = 200_000;
        playback.transport.current.as_mut().unwrap().live = Some(LiveStream {
            station: "Station".into(), announced: false, also_titled: Vec::new(),
            also_credited: Vec::new(), codec: None, bitrate: None, timed: false,
        });
        let station = TrayPanelMedia::from_view(Some(&playback), false);
        assert_eq!(station.title, "Station");
        assert!(station.artist.is_empty());
        assert_eq!(TrayPanelPosition::from_view(Some(&playback), false), TrayPanelPosition::Live);
        playback.transport.current.as_mut().unwrap().live.as_mut().unwrap().announced = true;
        let announced = TrayPanelMedia::from_view(Some(&playback), false);
        assert_eq!(announced.title, "Music & words");
        assert_eq!(announced.album, "Station");
    }

    #[test]
    fn freequency_tray_playback_rating_uses_library_scale() {
        let mut playback = view();
        Arc::make_mut(&mut playback.transport.current.as_mut().unwrap().row).track.state.rating = Some(7);
        let view = TrayPlayback::from_view(Some(&playback), false);
        assert_eq!(view.rating, Some(Some(7)));
        assert!(TrayPlayback::rating_label(Some(7)).ends_with("3½/5"));
        assert!(TrayPlayback::rating_label(Some(10)).ends_with("5/5"));
        assert_eq!(TrayPlayback::from_view(Some(&playback), true).rating, None);
        Arc::make_mut(&mut playback.transport.current.as_mut().unwrap().row).track.state.rating = Some(11);
        assert_eq!(TrayPlayback::from_view(Some(&playback), false).rating, Some(None));
    }

    #[test]
    fn freequency_tray_playback_bounded_safe_labels_and_volume() {
        assert_eq!(compact_text("  A\t &\n B\0  ", 30), "A & B");
        assert_eq!(compact_text("áéíóú", 3), "áéí…");
        let mut playback = view();
        playback.controls.volume = f64::NAN;
        assert_eq!(TrayPlayback::from_view(Some(&playback), false).volume_percent, None);
        playback.controls.volume = 2.0;
        assert_eq!(TrayPlayback::from_view(Some(&playback), false).volume_percent, Some(100));
        let media = playback.transport.current.as_mut().unwrap();
        Arc::make_mut(&mut media.row).track.state.favorite = true;
        assert_eq!(TrayPlayback::from_view(Some(&playback), false).favorite, Some(true));
    }
}
