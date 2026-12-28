//! Now playing files: what plays, kept in files of a folder the person picks, for streaming
//! software such as OBS to show. Each text file holds the words its template makes of the
//! track; the cover is a PNG. They are written again as the track changes and emptied when
//! nothing plays; a pause keeps them.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use parking_lot::Mutex;
use playback::{PlaybackProjection, TransportStatus, TransportView};
use serde::{Deserialize, Serialize};
use tracing::warn;

use crate::artwork::{self, CoverFormat};

/// The cover's size in the folder, in pixels on its longer side.
const COVER_SIZE: u32 = 512;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    /// The folder the files are written in; empty until one is picked.
    pub folder: String,
    pub texts: Vec<TextFile>,
    pub cover: bool,
    pub cover_name: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            folder: String::new(),
            texts: vec![
                TextFile::new("artist.txt", "{artist}"),
                TextFile::new("title.txt", "{title}"),
            ],
            cover: true,
            cover_name: "cover.png".into(),
        }
    }
}

impl Settings {
    /// A switch without a destination must not start a worker or read artwork.
    pub(super) fn active(&self) -> bool {
        self.enabled && !self.folder.trim().is_empty()
    }
}

/// A text file: its name in the folder and the template of what it holds.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct TextFile {
    pub name: String,
    pub template: String,
}

impl TextFile {
    fn new(name: &str, template: &str) -> Self {
        Self {
            name: name.into(),
            template: template.into(),
        }
    }
}

/// What a template can name, each as `{key}`, with what the page calls it.
pub const FIELDS: [(&str, &str); 7] = [
    ("title", localization::msgid("Title")),
    ("artist", localization::msgid("Artist")),
    ("album", localization::msgid("Album")),
    ("album_artist", localization::msgid("Album artist")),
    ("year", localization::msgid("Year")),
    ("track_number", localization::msgid("Track number")),
    ("duration", localization::msgid("Duration")),
];

/// The words `template` makes of what plays: each `{field}` of [`FIELDS`] becomes the track's,
/// empty where the track has none; anything else stays as written. A radio station's song
/// names the station as its album.
pub fn render(template: &str, transport: Option<&TransportView>) -> String {
    let Some((transport, metadata)) = transport
        .and_then(|transport| Some((transport, &transport.current.as_ref()?.row.track.metadata)))
    else {
        return String::new();
    };
    let duration_millis = match transport.duration_millis {
        0 => metadata.duration_millis.max(0) as u64,
        millis => millis,
    };
    let mut text = template.to_string();
    for (field, _) in FIELDS {
        let value = match field {
            "title" => metadata.title.clone(),
            "artist" => metadata.artist.clone(),
            "album" => metadata.album.clone(),
            "album_artist" => metadata
                .album_display_artist
                .clone()
                .filter(|artist| !artist.trim().is_empty())
                .unwrap_or_else(|| metadata.artist.clone()),
            "year" => metadata
                .year
                .map(|year| year.to_string())
                .unwrap_or_default(),
            "track_number" => (metadata.track_number > 0)
                .then(|| metadata.track_number.to_string())
                .unwrap_or_default(),
            "duration" => (duration_millis > 0)
                .then(|| {
                    crate::settings::presentation::format_duration((duration_millis / 1000) as u32)
                })
                .unwrap_or_default(),
            _ => unreachable!("every field is named"),
        };
        text = text.replace(&format!("{{{field}}}"), &value);
    }
    text
}

/// What plays as the files show it: the track while it plays or pauses, else none.
fn shown_transport(projection: Option<&PlaybackProjection>) -> Option<TransportView> {
    let transport = projection?.reporting_transport();
    let showing = matches!(
        transport.state,
        TransportStatus::Playing
            | TransportStatus::Buffering
            | TransportStatus::Paused
            | TransportStatus::Resolving
    );
    (showing && transport.current.is_some()).then_some(transport)
}

/// A file's place in the folder: its name alone, so a name never leads out of it.
fn place(folder: &str, name: &str) -> Option<PathBuf> {
    let name = Path::new(name.trim()).file_name()?;
    (!folder.trim().is_empty()).then(|| Path::new(folder.trim()).join(name))
}

/// What was asked to be written last, so an update that changes nothing in the files writes
/// nothing.
#[derive(Default)]
struct Shown {
    settings: Option<Settings>,
    texts: Vec<(PathBuf, String)>,
    /// The cover's place and the picture it holds.
    cover: Option<(PathBuf, Option<Vec<u8>>)>,
}

/// Revoked sessions cannot deliver queued text or cover changes. A new cover
/// generation also invalidates results that have already been queued.
struct Session {
    active: AtomicBool,
    cover_generation: AtomicU64,
}

impl Session {
    fn new() -> Self {
        Self {
            active: AtomicBool::new(true),
            cover_generation: AtomicU64::new(0),
        }
    }

    fn revoke(&self) {
        self.active.store(false, Ordering::SeqCst);
    }

    fn next_cover(&self) -> u64 {
        self.cover_generation.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn accepts(&self, generation: Option<u64>) -> bool {
        self.active.load(Ordering::SeqCst)
            && generation.is_none_or(|generation| {
                self.cover_generation.load(Ordering::SeqCst) == generation
            })
    }
}

enum Change {
    Write(PathBuf, Vec<u8>),
    Remove(PathBuf),
}

struct Job {
    change: Change,
    cover_generation: Option<u64>,
}

/// The shared lock is acquired before starting blocking I/O and moved into
/// that operation; a cancelled task cannot release it while I/O is in flight.
async fn run_job(
    writes: &Arc<tokio::sync::Mutex<()>>,
    session: &Arc<Session>,
    job: Job,
) {
    if !session.accepts(job.cover_generation) {
        return;
    }
    let guard = Arc::clone(writes).lock_owned().await;
    let session = Arc::clone(session);
    let _ = tokio::task::spawn_blocking(move || {
        let _guard = guard;
        if !session.accepts(job.cover_generation) {
            return;
        }
        let (path, result) = match job.change {
            Change::Write(path, bytes) => {
                let result = write(&path, &bytes);
                (path, result)
            }
            Change::Remove(path) => {
                let result = remove(&path);
                (path, result)
            }
        };
        if let Err(error) = result {
            warn!(%error, path = %path.display(), "could not write a now playing file");
        }
    }).await;
}

pub(super) struct Writer {
    artwork: artwork::Artwork,
    runtime: tokio::runtime::Handle,
    shown: Mutex<Shown>,
    jobs: tokio::sync::mpsc::UnboundedSender<Job>,
    session: Arc<Session>,
    cover_lookup: Mutex<Option<tokio::task::AbortHandle>>,
    worker: tokio::task::AbortHandle,
}

impl Writer {
    pub(super) fn new(
        artwork: artwork::Artwork,
        runtime: &tokio::runtime::Handle,
        writes: Arc<tokio::sync::Mutex<()>>,
    ) -> Self {
        let (jobs, mut queue) = tokio::sync::mpsc::unbounded_channel();
        let session = Arc::new(Session::new());
        let active = Arc::clone(&session);
        let worker = runtime.spawn(async move {
            while let Some(job) = queue.recv().await {
                run_job(&writes, &active, job).await;
            }
        }).abort_handle();
        Self {
            artwork,
            runtime: runtime.clone(),
            shown: Mutex::default(),
            jobs,
            session,
            cover_lookup: Mutex::default(),
            worker,
        }
    }

    pub(super) fn revoke(&self) {
        self.session.revoke();
        // Take the same lock as show() before cancelling the latest lookup.
        let _shown = self.shown.lock();
        if let Some(lookup) = self.cover_lookup.lock().take() {
            lookup.abort();
        }
        self.worker.abort();
    }

    /// Brings the files up to date with what plays and the settings.
    pub(super) fn show(
        &self,
        settings: &Settings,
        external: artwork::ExternalPolicy,
        projection: Option<&PlaybackProjection>,
    ) {
        let mut shown = self.shown.lock();
        if !settings.active() || !self.session.accepts(None) {
            return;
        }
        let transport = shown_transport(projection);
        if shown.settings.as_ref() != Some(settings) {
            *shown = Shown {
                settings: Some(settings.clone()),
                ..Shown::default()
            };
        }
        for text in &settings.texts {
            let Some(path) = place(&settings.folder, &text.name) else {
                continue;
            };
            let words = render(&text.template, transport.as_ref());
            if shown
                .texts
                .iter()
                .any(|(held, words_held)| held == &path && words_held == &words)
            {
                continue;
            }
            shown.texts.retain(|(held, _)| held != &path);
            shown.texts.push((path.clone(), words.clone()));
            let _ = self.jobs.send(Job {
                change: Change::Write(path, words.into_bytes()),
                cover_generation: None,
            });
        }
        let Some(path) = settings
            .cover
            .then(|| place(&settings.folder, &settings.cover_name))
            .flatten()
        else {
            return;
        };
        let binding = transport
            .as_ref()
            .and_then(|transport| transport.current.as_ref())
            .and_then(|media| media.row.track.artwork_binding.clone());
        if shown
            .cover
            .as_ref()
            .is_some_and(|(held, binding_held)| held == &path && binding_held == &binding)
        {
            return;
        }
        shown.cover = Some((path.clone(), binding.clone()));
        let generation = self.session.next_cover();
        let mut previous = self.cover_lookup.lock();
        if let Some(lookup) = previous.take() {
            lookup.abort();
        }
        let Some(binding) = binding else {
            let _ = self.jobs.send(Job {
                change: Change::Remove(path),
                cover_generation: Some(generation),
            });
            return;
        };
        let (artwork, jobs, session) = (
            self.artwork.clone(),
            self.jobs.clone(),
            Arc::clone(&self.session),
        );
        *previous = Some(self.runtime.spawn(async move {
            if !session.accepts(Some(generation)) {
                return;
            }
            let image =
                artwork::cover_image(&artwork, external, &binding, COVER_SIZE, CoverFormat::Png)
                    .await
                    .unwrap_or_else(|error| {
                        warn!(%error, "could not read the cover for now playing files");
                        None
                    });
            if !session.accepts(Some(generation)) {
                return;
            }
            let _ = jobs.send(Job {
                change: match image {
                    Some(image) => Change::Write(path, image),
                    None => Change::Remove(path),
                },
                cover_generation: Some(generation),
            });
        }).abort_handle());
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        self.revoke();
    }
}

/// Writes a file whole, so what reads it never meets half of one.
fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let folder = path.parent().ok_or(std::io::ErrorKind::InvalidInput)?;
    std::fs::create_dir_all(folder)?;
    #[cfg_attr(
        not(unix),
        expect(unused_mut, reason = "only Unix sets who may read it")
    )]
    let mut builder = tempfile::Builder::new();
    // Readable as any file the person makes there, not only by Rufin.
    #[cfg(unix)]
    builder.permissions(std::os::unix::fs::PermissionsExt::from_mode(0o666));
    let mut file = builder.tempfile_in(folder)?;
    std::io::Write::write_all(&mut file, bytes)?;
    file.persist(path).map_err(|error| error.error)?;
    Ok(())
}

fn remove(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freequency_export_requires_enabled_and_configured_destination() {
        let mut settings = Settings::default();
        assert!(!settings.active());
        settings.enabled = true;
        assert!(!settings.active());
        settings.folder = "   ".into();
        assert!(!settings.active());
        settings.folder = "overlay".into();
        assert!(settings.active());
        settings.enabled = false;
        assert!(!settings.active());
    }

    fn text_job(path: PathBuf, text: &[u8]) -> Job {
        Job { change: Change::Write(path, text.to_vec()), cover_generation: None }
    }

    #[tokio::test]
    async fn freequency_export_revoked_session_preserves_written_files() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("title.txt");
        let session = Arc::new(Session::new());
        let writes = Arc::new(tokio::sync::Mutex::new(()));
        run_job(&writes, &session, text_job(path.clone(), b"current")).await;
        assert_eq!(std::fs::read(&path).unwrap(), b"current");
        session.revoke();
        run_job(&writes, &session, text_job(path.clone(), b"stale")).await;
        run_job(&writes, &session, Job {
            change: Change::Remove(path.clone()), cover_generation: None,
        }).await;
        assert_eq!(std::fs::read(&path).unwrap(), b"current");
    }

    #[tokio::test]
    async fn freequency_export_stale_cover_cannot_overwrite_or_remove_current_cover() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("cover.png");
        let session = Arc::new(Session::new());
        let writes = Arc::new(tokio::sync::Mutex::new(()));
        let stale = session.next_cover();
        let latest = session.next_cover();
        run_job(&writes, &session, Job {
            change: Change::Write(path.clone(), b"new".to_vec()),
            cover_generation: Some(latest),
        }).await;
        run_job(&writes, &session, Job {
            change: Change::Write(path.clone(), b"old".to_vec()),
            cover_generation: Some(stale),
        }).await;
        run_job(&writes, &session, Job {
            change: Change::Remove(path.clone()), cover_generation: Some(stale),
        }).await;
        assert_eq!(std::fs::read(&path).unwrap(), b"new");
    }

    #[tokio::test]
    async fn freequency_export_rechecks_session_after_waiting_for_shared_io() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("title.txt");
        let writes = Arc::new(tokio::sync::Mutex::new(()));
        let old = Arc::new(Session::new());
        let new = Arc::new(Session::new());
        let guard = writes.lock().await;
        let pending = run_job(&writes, &old, text_job(path.clone(), b"old"));
        tokio::pin!(pending);
        assert!(futures_util::poll!(pending.as_mut()).is_pending());
        old.revoke();
        drop(guard);
        pending.await;
        assert!(!path.exists());
        run_job(&writes, &new, text_job(path.clone(), b"new")).await;
        assert_eq!(std::fs::read(&path).unwrap(), b"new");
    }

    #[test]
    fn a_template_names_the_track_and_keeps_other_words() {
        let view =
            crate::presence::discord::tests::test_view(1, "Album", TransportStatus::Playing, 0);
        let mut transport = view.transport;
        transport.duration_millis = 125_000;
        assert_eq!(
            render(
                "{artist} · {title} ({year}, {duration}) {mood}",
                Some(&transport)
            ),
            "Artist · Track (2026, 2:05) {mood}"
        );
        assert_eq!(
            render("{album_artist}: {album} #{track_number}", Some(&transport)),
            "Album Artist: Album #1"
        );
        assert_eq!(render("{title}", None), "");
    }

    #[test]
    fn a_name_stays_in_the_folder() {
        assert_eq!(
            place("/tmp/overlay", "../../etc/passwd"),
            Some(PathBuf::from("/tmp/overlay/passwd"))
        );
        assert_eq!(place("", "title.txt"), None);
        assert_eq!(place("/tmp/overlay", ".."), None);
    }
}
