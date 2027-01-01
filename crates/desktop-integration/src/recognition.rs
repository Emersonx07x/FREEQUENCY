//! On-demand external media-session identification. This is supplied metadata,
//! not acoustic recognition. No audio capture, remote calls, or control of
//! another app's media session.

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExternalTrack {
    pub source: String,
    pub title: String,
    pub artist: String,
    pub album: String,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RecognitionBatch {
    pub tracks: Vec<ExternalTrack>,
    /// Some sessions could not be inspected, lacked a title, or exceeded a limit.
    pub incomplete: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecognitionError {
    Cancelled,
    TimedOut,
    Unavailable,
}

/// Filter the registered app identifiers (all profiles), plus the executable
/// forms some desktop session providers use if the explicit AUMID is absent.
/// Match complete identities, not arbitrary substrings of an external app ID.
fn own_session(source: &str) -> bool {
    let source = source.trim();
    let leaf = source.rsplit(['\\', '/']).next().unwrap_or(source);
    [
        app_identity::APP_ID,
        app_identity::STABLE_APP_ID,
        app_identity::DEVELOPMENT_APP_ID,
        app_identity::NIGHTLY_APP_ID,
        "app.rufin.rufin",
        "app.rufin.rufin.Devel",
        "app.rufin.rufin.Nightly",
        "rufin.exe",
        "freequency.exe",
        "rufin",
        "freequency",
    ]
    .iter()
    .any(|identity| source.eq_ignore_ascii_case(identity) || leaf.eq_ignore_ascii_case(identity))
}

fn clean(value: &str, limit: usize) -> String {
    let value = value.chars().take(1024)
        .map(|ch| if ch.is_control() { ' ' } else { ch })
        .collect::<String>();
    let value = value.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = value.chars();
    let mut result = chars.by_ref().take(limit).collect::<String>();
    if chars.next().is_some() {
        result.push('…');
    }
    result
}

/// Apply the same display/matching bounds to all metadata origins. A truncated
/// field ends with an ellipsis so the catalog cannot treat it as exact.
pub fn supplied_track(source: &str, title: &str, artist: &str, album: &str) -> Option<ExternalTrack> {
    let title = clean(title, 180);
    let source_label = clean(source, 100);
    if source_label.is_empty() || title.is_empty() {
        return None;
    }
    Some(ExternalTrack {
        source: source_label,
        title,
        artist: clean(artist, 120),
        album: clean(album, 120),
    })
}

fn external_track(source: &str, title: &str, artist: &str, album: &str) -> Option<ExternalTrack> {
    if own_session(source) { return None; }
    let leaf = source.trim().rsplit(['\\', '/']).next().unwrap_or(source);
    let friendly = match leaf.to_ascii_lowercase().as_str() {
        "spotify.exe" => "Spotify",
        "chrome.exe" => "Google Chrome",
        "msedge.exe" => "Microsoft Edge",
        "firefox.exe" => "Firefox",
        "vlc.exe" => "VLC",
        _ => source,
    };
    supplied_track(friendly, title, artist, album)
}

/// Keep the source rows independently visible while respecting the resident
/// catalog's eight-query limit. A failed OS lookup must not hide valid own
/// metadata. Cancellation is never converted to a successful result.
pub fn merge_own_session(
    own: Option<ExternalTrack>,
    external: Result<RecognitionBatch, RecognitionError>,
) -> Result<RecognitionBatch, RecognitionError> {
    let Some(own) = own else { return external; };
    let mut batch = match external {
        Ok(batch) => batch,
        Err(RecognitionError::Cancelled) => return Err(RecognitionError::Cancelled),
        Err(_) => RecognitionBatch { tracks: Vec::new(), incomplete: true },
    };
    batch.tracks.insert(0, own);
    if batch.tracks.len() > 8 {
        batch.tracks.truncate(8);
        batch.incomplete = true;
    }
    Ok(batch)
}

#[cfg(target_os = "windows")]
mod native {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session,
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    };
    use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};
    use windows::core::RuntimeType;
    use windows_future::{AsyncStatus, IAsyncOperation};

    const TOTAL_WAIT: Duration = Duration::from_secs(8);
    const SESSION_WAIT: Duration = Duration::from_millis(1_500);
    const MAX_SESSIONS: u32 = 24;
    const MAX_RESULTS: usize = 8;

    // The worker owns this apartment, and releases every session before
    // uninitializing it. RequestAsync is not run on the GTK thread.
    // WinRT initialization is thread-affine: this guard must not move to
    // another thread, even if its caller is later refactored.
    struct Apartment(std::marker::PhantomData<std::rc::Rc<()>>);
    impl Apartment {
        #[allow(unsafe_code)]
        fn enter() -> Result<Self, RecognitionError> {
            // SAFETY: initialize WinRT on the calling worker thread before
            // creating any media-session objects. Only a successful call
            // constructs a guard, including S_FALSE (already initialized).
            unsafe { RoInitialize(RO_INIT_MULTITHREADED) }
                .map_err(|_| RecognitionError::Unavailable)?;
            Ok(Self(std::marker::PhantomData))
        }
    }
    impl Drop for Apartment {
        #[allow(unsafe_code)]
        fn drop(&mut self) {
            // SAFETY: exactly one successful initialization is paired with
            // this drop on the same thread; the !Send guard cannot migrate.
            // Session objects declared after the guard are dropped first.
            unsafe { RoUninitialize() };
        }
    }

    fn wait<T: RuntimeType + 'static>(
        operation: IAsyncOperation<T>,
        deadline: Instant,
        cancel: &AtomicBool,
    ) -> Result<T, RecognitionError> {
        loop {
            if cancel.load(Ordering::Relaxed) {
                let _ = operation.Cancel();
                return Err(RecognitionError::Cancelled);
            }
            if Instant::now() >= deadline {
                let _ = operation.Cancel();
                return Err(RecognitionError::TimedOut);
            }
            match operation.Status().map_err(|_| RecognitionError::Unavailable)? {
                AsyncStatus::Completed => return operation.GetResults().map_err(|_| RecognitionError::Unavailable),
                AsyncStatus::Started => std::thread::sleep(Duration::from_millis(25)),
                _ => return Err(RecognitionError::Unavailable),
            }
        }
    }

    fn playing(session: &Session) -> Result<bool, RecognitionError> {
        session.GetPlaybackInfo()
            .and_then(|info| info.PlaybackStatus())
            .map(|status| status == Status::Playing)
            .map_err(|_| RecognitionError::Unavailable)
    }

    /// A single bounded pass, only when explicitly requested by the user.
    /// It never calls TryPlay/Skip/etc., reads an audio device, or performs
    /// external lookups. OS metadata can be missing or stale.
    pub fn identify_external_sessions(cancel: &AtomicBool) -> Result<RecognitionBatch, RecognitionError> {
        if cancel.load(Ordering::Relaxed) {
            return Err(RecognitionError::Cancelled);
        }
        let _apartment = Apartment::enter()?;
        let deadline = Instant::now() + TOTAL_WAIT;
        let manager = wait(Manager::RequestAsync().map_err(|_| RecognitionError::Unavailable)?, deadline, cancel)?;
        let sessions = manager.GetSessions().map_err(|_| RecognitionError::Unavailable)?;
        let count = sessions.Size().map_err(|_| RecognitionError::Unavailable)?;
        let mut batch = RecognitionBatch { incomplete: count > MAX_SESSIONS, ..Default::default() };
        for index in 0..count.min(MAX_SESSIONS) {
            if cancel.load(Ordering::Relaxed) {
                return Err(RecognitionError::Cancelled);
            }
            if Instant::now() >= deadline || batch.tracks.len() >= MAX_RESULTS {
                batch.incomplete = true;
                break;
            }
            let Ok(session) = sessions.GetAt(index) else {
                batch.incomplete = true;
                continue;
            };
            let Ok(source) = session.SourceAppUserModelId() else {
                batch.incomplete = true;
                continue;
            };
            let source = source.to_string_lossy();
            if source.trim().is_empty() {
                batch.incomplete = true;
                continue;
            }
            if own_session(&source) {
                continue;
            }
            match playing(&session) {
                Ok(true) => {}
                Ok(false) => continue,
                Err(_) => { batch.incomplete = true; continue; }
            }
            let Ok(operation) = session.TryGetMediaPropertiesAsync() else {
                batch.incomplete = true;
                continue;
            };
            let properties = match wait(operation, deadline.min(Instant::now() + SESSION_WAIT), cancel) {
                Ok(properties) => properties,
                Err(RecognitionError::Cancelled) => return Err(RecognitionError::Cancelled),
                Err(_) => { batch.incomplete = true; continue; }
            };
            // Do not report a session that stopped or paused during the read.
            if !playing(&session).unwrap_or(false) {
                batch.incomplete = true;
                continue;
            }
            let title = properties.Title().map(|value| value.to_string_lossy()).unwrap_or_default();
            let artist = properties.Artist().map(|value| value.to_string_lossy()).unwrap_or_default();
            let album = properties.AlbumTitle().map(|value| value.to_string_lossy()).unwrap_or_default();
            if let Some(track) = external_track(&source, &title, &artist, &album) {
                if !batch.tracks.contains(&track) {
                    batch.tracks.push(track);
                }
            } else {
                batch.incomplete = true;
            }
        }
        if cancel.load(Ordering::Relaxed) {
            return Err(RecognitionError::Cancelled);
        }
        Ok(batch)
    }
}

#[cfg(target_os = "windows")]
pub use native::identify_external_sessions;

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "windows")]
    #[test]
    fn freequency_recognition_cancelled_does_not_query_windows() {
        let cancel = std::sync::atomic::AtomicBool::new(true);
        assert_eq!(
            identify_external_sessions(&cancel),
            Err(RecognitionError::Cancelled),
        );
    }

    #[test]
    fn freequency_recognition_excludes_registered_player_and_executable_paths() {
        for source in [
            app_identity::STABLE_APP_ID, app_identity::DEVELOPMENT_APP_ID, app_identity::NIGHTLY_APP_ID,
            "LOCAL.FREEQUENCY.PLAYER", "C:\\Apps\\FREEQUENCY\\rufin.exe", "C:/Apps/freequency.exe",
        ] {
            assert!(own_session(source), "{source}");
            assert!(external_track(source, "Title", "Artist", "Album").is_none());
        }
        assert!(!own_session("Other.Freequency.Radio"));
        assert!(!own_session("Browser.App"));
        assert!(external_track("Browser.App", "Title", "", "").is_some());
        assert_eq!(external_track("C:/Apps/spotify.exe", "Title", "", "").unwrap().source, "Spotify");
        assert_eq!(external_track("Other.Spotify", "Title", "", "").unwrap().source, "Other.Spotify");
    }

    #[test]
    fn freequency_recognition_unifies_own_and_external_without_hiding_partial_failure() {
        let own = supplied_track("FREEQUENCY", "A", "Artist", "Album").unwrap();
        let external = supplied_track("Browser", "A", "Artist", "Album").unwrap();
        let batch = merge_own_session(Some(own.clone()), Ok(RecognitionBatch {
            tracks: vec![external.clone(); 8],
            incomplete: false,
        })).unwrap();
        assert_eq!(batch.tracks.len(), 8);
        assert_eq!(batch.tracks[0], own);
        assert_eq!(batch.tracks[1], external);
        assert!(batch.incomplete);
        let partial = merge_own_session(Some(own.clone()), Err(RecognitionError::TimedOut)).unwrap();
        assert_eq!(partial.tracks, vec![own.clone()]);
        assert!(partial.incomplete);
        assert_eq!(merge_own_session(Some(own), Err(RecognitionError::Cancelled)),
            Err(RecognitionError::Cancelled));
        assert_eq!(merge_own_session(None, Err(RecognitionError::Unavailable)),
            Err(RecognitionError::Unavailable));
    }

    #[test]
    fn freequency_recognition_does_not_invent_metadata_and_bounds_text() {
        assert!(external_track("", "Title", "Artist", "Album").is_none());
        assert!(external_track("Browser", " \n\t ", "Artist", "Album").is_none());
        let track = external_track("Browser", "  A\t&B\nC ", "", "").unwrap();
        assert_eq!(track.title, "A &B C");
        assert!(track.artist.is_empty() && track.album.is_empty());
        let long = external_track("Browser", &"á".repeat(200), "", "").unwrap();
        assert_eq!(long.title.chars().count(), 181);
        assert!(long.title.ends_with('…'));
    }
}
