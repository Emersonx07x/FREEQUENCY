//! FREEQUENCY's artist photo override. Use the existing per-artist preference
//! and native artwork pipeline; never modify album covers or music files.
use crate::shell::shell::Shell;
use adw::prelude::*;
use library::{ArtistRow, ArtworkCandidate, ArtworkImage, SourceId};
use rufin_core::artwork::ArtworkBinding;
use rufin_core::settings::app::{ArtistMediaArea, ArtistMediaFit, ArtistMediaFraming, ArtistMediaGalleryEntry, ArtistMediaOverride, ArtistMediaScope, AppearancePreferences};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::UNIX_EPOCH;

const IMAGE_LIMIT: u64 = 32 * 1024 * 1024;

pub(crate) fn key(uri: &str, album_artist: bool) -> String {
    format!("{}:{uri}", if album_artist { "album-artist" } else { "artist" })
}

pub(crate) fn has_custom(shell: &Shell, uri: &str, album_artist: bool) -> bool {
    shell
        .settings
        .current
        .borrow()
        .appearance
        .freequency_artist_images
        .contains_key(&key(uri, album_artist))
}

pub(crate) fn framing(shell: &Shell, uri: &str, album_artist: bool, area: ArtistMediaArea) -> ArtistMediaFraming {
    let settings = shell.settings.current.borrow();
    let mut framing = settings.appearance.artist_framing(&key(uri, album_artist), area);
    // The preference stays intact; the economic policy suppresses only the effect.
    if settings.application.decorative_motion_reduced() { framing.blur = 0; }
    framing
}

pub(crate) fn motion_enabled(shell: &Shell) -> bool {
    let settings = shell.settings.current.borrow();
    settings.appearance.freequency_artist_motion && !settings.application.decorative_motion_reduced()
}

pub(crate) fn has_motion(shell: &Shell, uri: &str, album_artist: bool) -> bool {
    shell.settings.current.borrow().appearance.freequency_artist_motion_images
        .contains_key(&key(uri, album_artist))
}

pub(crate) fn binding(shell: &Shell, row: &ArtistRow) -> ArtworkBinding {
    binding_for(shell, &row.media_uri, row.album_artist,
        row.artwork_binding.as_deref().unwrap_or_default(), ArtistMediaArea::Library)
}

pub(crate) fn motion_binding(shell: &Shell, row: &ArtistRow) -> ArtworkBinding {
    binding_for(shell, &row.media_uri, row.album_artist,
        row.artwork_binding.as_deref().unwrap_or_default(), ArtistMediaArea::ArtistPage)
}

fn area_override<'a>(
    appearance: &'a AppearancePreferences, identity: &str, area: ArtistMediaArea,
) -> Option<&'a ArtistMediaOverride> {
    appearance.freequency_artist_media_areas.get(identity)?.get(&area)
}

/// The grid never starts an animation session. Explicit motion there may
/// supply its poster while motion is enabled. A disabled or missing motion
/// falls back to the principal still and finally the catalog candidates.
fn media_paths<'a>(
    appearance: &'a AppearancePreferences, identity: &str, area: ArtistMediaArea, enabled: bool,
) -> Vec<(&'a str, &'static str)> {
    let mut paths = Vec::new();
    let selection = area_override(appearance, identity, area);
    match selection {
        Some(ArtistMediaOverride::Automatic) => return paths,
        Some(ArtistMediaOverride::Still(path)) => paths.push((path.as_str(), "freequency-artist-photo")),
        Some(ArtistMediaOverride::Motion(path)) if enabled => {
            paths.push((path.as_str(), "freequency-artist-motion"));
        }
        _ => {}
    }
    if selection.is_none() && enabled && area != ArtistMediaArea::Library {
        if let Some(path) = appearance.freequency_artist_motion_images.get(identity) {
            paths.push((path.as_str(), "freequency-artist-motion"));
        }
    }
    if let Some(path) = appearance.freequency_artist_images.get(identity) {
        if !paths.iter().any(|(existing, _)| *existing == path.as_str()) {
            paths.push((path.as_str(), "freequency-artist-photo"));
        }
    }
    paths
}

pub(crate) fn area_animates(shell: &Shell, uri: &str, album_artist: bool, area: ArtistMediaArea) -> bool {
    if area == ArtistMediaArea::Library || !motion_enabled(shell) {
        return false;
    }
    let settings = shell.settings.current.borrow();
    let identity = key(uri, album_artist);
    match area_override(&settings.appearance, &identity, area) {
        Some(ArtistMediaOverride::Still(_) | ArtistMediaOverride::Automatic) => false,
        Some(ArtistMediaOverride::Motion(path)) => local_candidate(path, "freequency-artist-motion").is_some(),
        None => area == ArtistMediaArea::ArtistPage
            || settings.appearance.freequency_artist_motion_images.contains_key(&identity),
    }
}

pub(crate) fn binding_for(
    shell: &Shell, uri: &str, album_artist: bool, original: &[u8], area: ArtistMediaArea,
) -> ArtworkBinding {
    let identity = key(uri, album_artist);
    let enabled = motion_enabled(shell);
    let settings = shell.settings.current.borrow();
    let mut preferred = media_paths(&settings.appearance, &identity, area, enabled)
        .into_iter().filter_map(|(path, source)| local_candidate(path, source))
        .collect::<Vec<_>>();
    if preferred.is_empty() {
        return ArtworkBinding::opaque(original);
    }
    let original_candidates: Vec<ArtworkCandidate> = serde_json::from_slice(original).unwrap_or_default();
    preferred.extend(original_candidates);
    serde_json::to_vec(&preferred)
        .map(|bytes| ArtworkBinding::opaque(&bytes))
        .unwrap_or_else(|_| ArtworkBinding::opaque(original))
}

/// The lyrics context is value-based, not track-based. Two tracks sharing
/// the same scoped media and cover do not restart the artist's animation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct LyricsMediaContext {
    pub media: Vec<ArtistMediaOverride>,
    pub cover: Vec<u8>,
    pub rotation: Option<ArtistMediaOverride>,
}

impl LyricsMediaContext {
    pub(crate) fn for_track(shell: &Shell, track: &library::TrackView) -> Self {
        let settings = shell.settings.current.borrow();
        Self {
            media: settings.appearance.artist_lyrics_context(&track.media_uri, track.links.album_media_uri.as_deref()),
            cover: track.artwork_binding.clone().unwrap_or_default(),
            rotation: None,
        }
    }
}

/// Advance only at a distinct track boundary; no timer and no gallery scan on playback ticks.
#[derive(Default)]
pub(crate) struct GalleryCycleCursor {
    identity: String,
    track: String,
    current: Option<ArtistMediaOverride>,
}

fn next_gallery_media(gallery: &[ArtistMediaGalleryEntry], previous: Option<&ArtistMediaOverride>) -> Option<ArtistMediaOverride> {
    if gallery.is_empty() { return None; }
    let next = previous.and_then(|media| gallery.iter().position(|entry| &entry.media == media))
        .map_or(0, |index| (index + 1) % gallery.len());
    gallery.get(next).map(|entry| entry.media.clone())
}

impl GalleryCycleCursor {
    pub(crate) fn select(
        &mut self, shell: &Shell, artist: Option<(&str, bool)>, track: &str, context: &LyricsMediaContext,
    ) -> Option<ArtistMediaOverride> {
        let Some((uri, album_artist)) = artist else { *self = Self::default(); return None; };
        let identity = key(uri, album_artist);
        let settings = shell.settings.current.borrow();
        let appearance = &settings.appearance;
        if !appearance.freequency_artist_gallery_cycle.contains(&identity)
            || !appearance.freequency_artist_motion || settings.application.decorative_motion_reduced()
        {
            *self = Self::default();
            return None;
        }
        if !context.media.is_empty() || area_override(appearance, &identity, ArtistMediaArea::Lyrics).is_some() {
            // Fixed associations always win. Retain the cursor for the next unassigned track.
            return None;
        }
        if self.identity == identity && self.track == track { return self.current.clone(); }
        let gallery = appearance.artist_gallery(&identity);
        let previous = if self.identity == identity { self.current.as_ref() } else { None };
        self.current = next_gallery_media(&gallery, previous);
        self.identity = identity;
        self.track = track.to_owned();
        self.current.clone()
    }
}

fn contextual_candidates(context: &LyricsMediaContext, enabled: bool) -> Vec<(ArtworkCandidate, bool)> {
    context.media.iter().filter_map(|media| match media {
        ArtistMediaOverride::Still(path) => local_candidate(path, "freequency-artist-photo").map(|candidate| (candidate, false)),
        ArtistMediaOverride::Motion(path) if enabled => local_candidate(path, "freequency-artist-motion").map(|candidate| (candidate, true)),
        _ => None,
    }).collect()
}

pub(crate) fn lyrics_binding(
    shell: &Shell, artist: Option<(&str, bool)>, original: &[u8], context: &LyricsMediaContext,
) -> (ArtworkBinding, bool) {
    let enabled = motion_enabled(shell);
    let mut scoped = contextual_candidates(context, enabled);
    // The cursor supplies rotation only when the lyrics area follows the principal media.
    if scoped.is_empty() && let Some(media) = &context.rotation {
        let candidate = match media {
            ArtistMediaOverride::Still(path) => local_candidate(path, "freequency-artist-photo").map(|candidate| (candidate, false)),
            ArtistMediaOverride::Motion(path) if enabled => local_candidate(path, "freequency-artist-motion").map(|candidate| (candidate, true)),
            _ => None,
        };
        scoped.extend(candidate);
    }
    let animate = scoped.first().map(|(_, animate)| *animate).unwrap_or_else(|| {
        artist.is_some_and(|(uri, album_artist)| area_animates(shell, uri, album_artist, ArtistMediaArea::Lyrics))
    });
    let mut candidates = scoped.into_iter().map(|(candidate, _)| candidate).collect::<Vec<_>>();
    if let Some((uri, album_artist)) = artist {
        let settings = shell.settings.current.borrow();
        candidates.extend(media_paths(&settings.appearance, &key(uri, album_artist), ArtistMediaArea::Lyrics, enabled)
            .into_iter().filter_map(|(path, source)| local_candidate(path, source)));
    }
    // The original artist artwork precedes the track/album cover fallback.
    candidates.extend(serde_json::from_slice::<Vec<ArtworkCandidate>>(original).unwrap_or_default());
    candidates.extend(serde_json::from_slice::<Vec<ArtworkCandidate>>(&context.cover).unwrap_or_default());
    if candidates.is_empty() {
        return (ArtworkBinding::opaque(if original.is_empty() { &context.cover } else { original }), false);
    }
    let binding = serde_json::to_vec(&candidates).map(|bytes| ArtworkBinding::opaque(&bytes))
        .unwrap_or_else(|_| ArtworkBinding::opaque(original));
    (binding, animate)
}

fn local_candidate(path: &str, source: &str) -> Option<ArtworkCandidate> {
    let metadata = std::fs::metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() > IMAGE_LIMIT {
        return None;
    }
    let revision = format!("{}:{}", metadata.len(),
        metadata.modified().ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |duration| duration.as_nanos()));
    Some(ArtworkCandidate::new(
        ArtworkImage::Local {
            source_id: SourceId::new(source),
            path: path.to_owned(),
            revision,
            picture_index: None,
        }, None,
    ))
}

pub(crate) fn choose(shell: &Rc<Shell>, uri: &str, album_artist: bool) {
    choose_principal(shell, uri, album_artist, &localization::tr("Select artist image"));
}

/// Read at most the existing import limit, including when a file grows after stat.
fn read_image_bytes(path: &Path) -> Option<Vec<u8>> {
    use std::io::Read;
    let file = std::fs::File::open(path).ok()?;
    if !file.metadata().is_ok_and(|m| m.is_file() && m.len() <= IMAGE_LIMIT) {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(IMAGE_LIMIT + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= IMAGE_LIMIT).then_some(bytes)
}

/// Validate actual GIF/WebP animation data rather than trusting the suffix.
fn valid_motion(path: &Path) -> bool {
    read_image_bytes(path).is_some_and(|bytes| valid_motion_bytes(&bytes))
}

fn valid_motion_bytes(bytes: &[u8]) -> bool {
    classify_motion(bytes).is_ok_and(|animated| animated)
}

fn classify_motion(bytes: &[u8]) -> Result<bool, MotionImportError> {
    if !(bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a")
        || (bytes.starts_with(b"RIFF") && bytes.get(8..12).is_some_and(|signature| signature == b"WEBP")))
    {
        return Ok(false);
    }
    let Some(mut animation) = rufin_core::artwork::Animation::new(bytes.into(), 128)
        .map_err(|_| MotionImportError::InvalidImage)? else { return Ok(false); };
    if matches!(animation.next_frame(), Ok(Some(_)))
        && matches!(animation.next_frame(), Ok(Some(_)))
    {
        Ok(true)
    } else {
        Err(MotionImportError::InvalidImage)
    }
}

struct PendingMotion {
    identity: String,
    cancelled: bool,
}

thread_local! {
    // One bounded background import at a time; a reset invalidates its result.
    static PENDING_MOTION: RefCell<Option<PendingMotion>> = const { RefCell::new(None) };
    static ARTIST_DROP_DIALOG: RefCell<Option<gtk::glib::WeakRef<adw::Dialog>>> = const { RefCell::new(None) };
}

/// A local file drop must never fall through to music import while this modal is mapped.
pub(crate) fn artist_drop_dialog_mapped() -> bool {
    ARTIST_DROP_DIALOG.with(|current| current.borrow().as_ref()
        .and_then(|dialog| dialog.upgrade()).is_some_and(|dialog| dialog.is_mapped()))
}

enum PreparedMotion {
    Original(PathBuf),
    Imported(tempfile::NamedTempFile),
}

enum MotionImportError {
    InvalidImage,
    Video(audio_processing::ArtistMotionError),
    Save,
}

impl MotionImportError {
    fn message(&self) -> String {
        use audio_processing::ArtistMotionError;
        match self {
            Self::InvalidImage => localization::tr("Choose an animated GIF or WebP up to 32 MB."),
            Self::Video(ArtistMotionError::TooLong) => localization::tr("Choose a video up to 15 seconds long."),
            Self::Video(ArtistMotionError::TooLarge) => localization::tr("The video or its animation is too large. Choose a smaller clip."),
            Self::Video(_) => localization::tr("Could not import the video. Choose a supported MP4 or WebM clip."),
            Self::Save => localization::tr("Could not save the artist animation."),
        }
    }
}

fn is_video(path: &Path) -> bool {
    path.extension().and_then(|ext| ext.to_str()).is_some_and(|ext|
        ext.eq_ignore_ascii_case("mp4") || ext.eq_ignore_ascii_case("webm"))
}

fn prepare_motion(path: PathBuf) -> Result<PreparedMotion, MotionImportError> {
    use std::io::Write;
    if !is_video(&path) {
        return if valid_motion(&path) {
            Ok(PreparedMotion::Original(path))
        } else {
            Err(MotionImportError::InvalidImage)
        };
    }
    let bytes = audio_processing::artist_motion_webp(&path).map_err(MotionImportError::Video)?;
    let directory = rufin_core::paths::roots().data_dir().join("artist-motion");
    std::fs::create_dir_all(&directory).map_err(|_| MotionImportError::Save)?;
    let mut imported = tempfile::Builder::new().prefix("motion-").suffix(".webp")
        .tempfile_in(directory).map_err(|_| MotionImportError::Save)?;
    imported.write_all(&bytes).map_err(|_| MotionImportError::Save)?;
    imported.flush().map_err(|_| MotionImportError::Save)?;
    // Verify that the existing artwork decoder can play our derived file
    // before ever replacing the artist's current preference.
    if !valid_motion(imported.path()) {
        return Err(MotionImportError::Video(audio_processing::ArtistMotionError::Decode));
    }
    Ok(PreparedMotion::Imported(imported))
}

#[derive(Debug, PartialEq, Eq)]
enum GalleryDropKind {
    Still,
    MaybeAnimated,
    Video,
}

fn gallery_drop_kind(path: &Path) -> Option<GalleryDropKind> {
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "gif" | "webp" => Some(GalleryDropKind::MaybeAnimated),
        "mp4" | "webm" => Some(GalleryDropKind::Video),
        "jpg" | "jpeg" | "png" | "bmp" | "tif" | "tiff" | "jxl" => Some(GalleryDropKind::Still),
        _ => None,
    }
}

enum PreparedGalleryDrop {
    Still(PathBuf),
    Motion(PreparedMotion),
}

fn prepare_gallery_drop(path: PathBuf, kind: GalleryDropKind) -> Result<PreparedGalleryDrop, MotionImportError> {
    if kind == GalleryDropKind::Video {
        return prepare_motion(path).map(PreparedGalleryDrop::Motion);
    }
    let bytes = read_image_bytes(&path).ok_or(MotionImportError::InvalidImage)?;
    if classify_motion(&bytes)? {
        return Ok(PreparedGalleryDrop::Motion(PreparedMotion::Original(path)));
    }
    // The artwork service, not the platform GTK texture loader, defines
    // which still images the player can actually display (including WebP).
    // Do not rewrite or recompress the original file.
    if rufin_core::artwork::decode_rgba(&bytes, 128).is_err() {
        return Err(MotionImportError::InvalidImage);
    }
    Ok(PreparedGalleryDrop::Still(path))
}

fn install_gallery_drop(
    shell: &Rc<Shell>, dialog: &adw::Dialog, identity: String, zone: &gtk::Box,
    on_import: impl Fn(&Rc<Shell>, ArtistMediaOverride) + 'static,
) {
    let target = gtk::DropTarget::new(gtk::gdk::FileList::static_type(), gtk::gdk::DragAction::COPY);
    let weak = Rc::downgrade(shell);
    let dialog = dialog.downgrade();
    let on_import = Rc::new(on_import);
    target.connect_drop(move |_, value, _, _| {
        let Some(shell) = weak.upgrade() else { return false; };
        let path = value.get::<gtk::gdk::FileList>().ok().and_then(|list| {
            let files = list.files();
            if files.len() == 1 { files[0].path() } else { None }
        });
        let Some((path, kind)) = path.and_then(|path| gallery_drop_kind(&path).map(|kind| (path, kind))) else {
            shell.control_feedback.show_feedback_toast(localization::tr("Drop one supported local image or video."));
            return true;
        };
        let started = PENDING_MOTION.with(|pending| {
            let mut pending = pending.borrow_mut();
            if pending.is_some() { return false; }
            *pending = Some(PendingMotion { identity: identity.clone(), cancelled: false });
            true
        });
        if !started {
            shell.control_feedback.show_feedback_toast(localization::tr("Another artist animation is being prepared."));
            return true;
        }
        let weak = Rc::downgrade(&shell);
        let identity = identity.clone();
        let dialog = dialog.clone();
        let on_import = on_import.clone();
        let task = shell.products.runtime.spawn(async move {
            tokio::task::spawn_blocking(move || prepare_gallery_drop(path, kind)).await
                .unwrap_or(Err(MotionImportError::Save))
        });
        gtk::glib::spawn_future_local(async move {
            let result = task.await.unwrap_or(Err(MotionImportError::Save));
            let active = PENDING_MOTION.with(|pending| pending.borrow_mut().take()
                .is_some_and(|request| !request.cancelled));
            let Some(shell) = weak.upgrade() else { return; };
            if !active || !dialog.upgrade().is_some_and(|dialog| dialog.is_mapped()) { return; }
            let (media, derived) = match result {
                Ok(PreparedGalleryDrop::Still(path)) => {
                    (ArtistMediaOverride::Still(path.to_string_lossy().into_owned()), None)
                }
                Ok(PreparedGalleryDrop::Motion(PreparedMotion::Original(path))) =>
                    (ArtistMediaOverride::Motion(path.to_string_lossy().into_owned()), None),
                Ok(PreparedGalleryDrop::Motion(PreparedMotion::Imported(file))) => match file.keep() {
                    Ok((_, path)) => (ArtistMediaOverride::Motion(path.to_string_lossy().into_owned()), Some(path)),
                    Err(_) => {
                        shell.control_feedback.show_feedback_toast(MotionImportError::Save.message());
                        return;
                    }
                },
                Err(MotionImportError::InvalidImage) => {
                    shell.control_feedback.show_feedback_toast(localization::tr("Invalid image or image larger than 32 MB."));
                    return;
                }
                Err(error) => { shell.control_feedback.show_feedback_toast(error.message()); return; }
            };
            // A duplicate is a successful no-op; never delete an original file.
            let saved = shell.settings.update_app_settings("FREEQUENCY artist gallery drop", |settings|
                settings.appearance.add_artist_gallery_media(&identity, media.clone()));
            let present = shell.settings.current.borrow().appearance.artist_gallery(&identity)
                .iter().any(|entry| entry.media == media);
            if saved.is_none() && !present {
                if let Some(path) = derived { let _ = std::fs::remove_file(path); }
                shell.control_feedback.show_feedback_toast(localization::tr("Could not save artist image"));
                return;
            }
            on_import(&shell, media);
            shell.control_feedback.show_feedback_toast(localization::tr("Artist media added to gallery."));
        });
        true
    });
    zone.add_controller(target);
}

pub(crate) fn choose_motion(shell: &Rc<Shell>, uri: &str, album_artist: bool) {
    choose_principal(shell, uri, album_artist, &localization::tr("Select artist animation or video"));
}

/// Both entry points use the same classifier and bounded worker. The chosen
/// file determines the destination; stills never overwrite motion or vice versa.
fn choose_principal(shell: &Rc<Shell>, uri: &str, album_artist: bool, title: &str) {
    let filter = gtk::FileFilter::new();
    filter.set_name(Some(&localization::tr("Artist media files")));
    filter.add_mime_type("image/*");
    filter.add_mime_type("video/mp4");
    filter.add_mime_type("video/webm");
    for pattern in ["*.gif", "*.GIF", "*.webp", "*.WEBP", "*.jxl", "*.JXL", "*.mp4", "*.MP4", "*.webm", "*.WEBM"] {
        filter.add_pattern(pattern);
    }
    let filters = gtk::gio::ListStore::new::<gtk::FileFilter>();
    filters.append(&filter);
    let images = gtk::FileFilter::new();
    images.set_name(Some(&localization::tr("Images")));
    images.add_mime_type("image/*");
    filters.append(&images);
    let motion = gtk::FileFilter::new();
    motion.set_name(Some(&localization::tr("Animations and videos")));
    for mime in ["image/gif", "image/webp", "video/mp4", "video/webm"] {
        motion.add_mime_type(mime);
    }
    for pattern in ["*.gif", "*.GIF", "*.webp", "*.WEBP", "*.mp4", "*.MP4", "*.webm", "*.WEBM"] {
        motion.add_pattern(pattern);
    }
    filters.append(&motion);
    let dialog = gtk::FileDialog::builder()
        .title(title)
        .build();
    dialog.set_filters(Some(&filters));
    dialog.set_default_filter(Some(&filter));
    let weak = Rc::downgrade(shell);
    let window = shell.chrome.window.clone();
    let identity = key(uri, album_artist);
    gtk::glib::spawn_future_local(async move {
        let Ok(file) = dialog.open_future(Some(&window)).await else { return };
        let Some(shell) = weak.upgrade() else { return };
        let Some(path) = file.path() else {
            shell.control_feedback.show_feedback_toast(localization::tr("Choose a local image file."));
            return;
        };
        let started = PENDING_MOTION.with(|pending| {
            let mut pending = pending.borrow_mut();
            if pending.is_some() { return false; }
            *pending = Some(PendingMotion { identity: identity.clone(), cancelled: false });
            true
        });
        if !started {
            shell.control_feedback.show_feedback_toast(
                localization::tr("Another artist animation is being prepared."));
            return;
        }
        let kind = gallery_drop_kind(&path).unwrap_or(GalleryDropKind::Still);
        if kind == GalleryDropKind::Video {
            shell.control_feedback.show_feedback_toast(localization::tr("Preparing artist video…"));
        }
        let task = shell.products.runtime.spawn(async move {
            tokio::task::spawn_blocking(move || prepare_gallery_drop(path, kind)).await
                .unwrap_or(Err(MotionImportError::Save))
        });
        drop(shell);
        let result = task.await.unwrap_or(Err(MotionImportError::Save));
        let Some(shell) = weak.upgrade() else {
            PENDING_MOTION.with(|pending| pending.borrow_mut().take());
            return;
        };
        let valid_request = PENDING_MOTION.with(|pending| {
            pending.borrow().as_ref().is_some_and(|request| !request.cancelled)
        });
        // Ask before replacing an existing principal animation. The derived
        // tempfile is not retained until the user confirms.
        let replace_motion = valid_request && match &result {
            Ok(PreparedGalleryDrop::Motion(motion)) => {
                let settings = shell.settings.current.borrow();
                settings.appearance.freequency_artist_motion_images.get(&identity)
                    .is_some_and(|previous| match motion {
                        PreparedMotion::Original(path) => Path::new(previous) != path.as_path(),
                        PreparedMotion::Imported(_) => true,
                    })
            }
            _ => false,
        };
        let confirmed = if replace_motion {
            let confirm = adw::AlertDialog::builder()
                .heading(localization::tr("Replace artist animation?"))
                .body(localization::tr("The previous animation remains available in the artist gallery."))
                .build();
            confirm.add_response("cancel", &localization::tr("Cancel"));
            confirm.add_response("replace", &localization::tr("Replace"));
            confirm.set_close_response("cancel");
            confirm.choose_future(Some(&window)).await == "replace"
        } else { true };
        let active = PENDING_MOTION.with(|pending| pending.borrow_mut().take()
            .is_some_and(|request| !request.cancelled));
        if !active || !confirmed { return; }
        let (path, motion, imported) = match result {
            Ok(PreparedGalleryDrop::Still(path)) => (path, false, false),
            Ok(PreparedGalleryDrop::Motion(PreparedMotion::Original(path))) => (path, true, false),
            Ok(PreparedGalleryDrop::Motion(PreparedMotion::Imported(file))) => match file.keep() {
                Ok((_, path)) => (path, true, true),
                Err(_) => {
                    shell.control_feedback.show_feedback_toast(MotionImportError::Save.message());
                    return;
                }
            },
            Err(MotionImportError::InvalidImage) => {
                shell.control_feedback.show_feedback_toast(localization::tr("Invalid image or image larger than 32 MB."));
                return;
            }
            Err(error) => {
                shell.control_feedback.show_feedback_toast(error.message());
                return;
            }
        };
        let path_text = path.to_string_lossy().into_owned();
        let changed = shell.settings.update_app_settings("FREEQUENCY artist media", |settings| {
            let remembered = settings.appearance.remember_artist_gallery(&identity);
            let map = if motion { &mut settings.appearance.freequency_artist_motion_images }
                else { &mut settings.appearance.freequency_artist_images };
            let selected = map.insert(identity.clone(), path_text.clone()).as_ref() != Some(&path_text);
            let stored = settings.appearance.remember_artist_gallery(&identity);
            remembered || selected || stored
        });
        let selected = {
            let settings = shell.settings.current.borrow();
            let map = if motion { &settings.appearance.freequency_artist_motion_images }
                else { &settings.appearance.freequency_artist_images };
            map.get(&identity) == Some(&path_text)
        };
        if changed.is_none() && !selected {
            if imported { let _ = std::fs::remove_file(&path); }
            shell.control_feedback.show_feedback_toast(localization::tr("Could not save artist image"));
            return;
        }
        if imported {
            shell.control_feedback.show_feedback_toast(localization::tr("Artist video imported."));
        }
        shell.player_ui.reload_freequency_artist();
        shell.refresh_mounted_catalog();
    });
}

pub(crate) fn reset_motion(shell: &Rc<Shell>, uri: &str, album_artist: bool) {
    let identity = key(uri, album_artist);
    cancel_pending_import(&identity);
    let _ = shell.settings.update_app_settings("FREEQUENCY artist motion", |settings| {
        let remembered = settings.appearance.remember_artist_gallery(&identity);
        let removed = settings.appearance.freequency_artist_motion_images.remove(&identity).is_some();
        remembered || removed
    });
    shell.player_ui.reload_freequency_artist();
    shell.refresh_mounted_catalog();
}

fn cancel_pending_import(identity: &str) {
    PENDING_MOTION.with(|pending| {
        if let Some(request) = pending.borrow_mut().as_mut()
            && request.identity == identity
        {
            request.cancelled = true;
        }
    });
}

pub(crate) fn reset(shell: &Rc<Shell>, uri: &str, album_artist: bool) {
    let identity = key(uri, album_artist);
    cancel_pending_import(&identity);
    let _ = shell.settings.update_app_settings("FREEQUENCY artist photo", |settings| {
        let remembered = settings.appearance.remember_artist_gallery(&identity);
        let removed = settings.appearance.freequency_artist_images.remove(&identity).is_some();
        remembered || removed
    });
    shell.player_ui.reload_freequency_artist();
    shell.refresh_mounted_catalog();
}

fn gallery_label(media: &ArtistMediaOverride) -> String {
    let (path, kind) = match media {
        ArtistMediaOverride::Still(path) => (path, "Photo"),
        ArtistMediaOverride::Motion(path) => (path, "Animation"),
        ArtistMediaOverride::Automatic => return localization::tr("Use automatic artist image"),
    };
    let name = Path::new(path).file_name().and_then(|name| name.to_str()).unwrap_or(path);
    format!("{} — {name}", localization::tr(kind))
}

/// Keep a single static preview alive irrespective of the size of the gallery.
/// Use the same artwork pipeline, including cancellation on rebinding.
fn gallery_group(shell: &Rc<Shell>, identity: &str, gallery: &[ArtistMediaGalleryEntry]) -> adw::PreferencesGroup {
    use localization::tr;
    let group = adw::PreferencesGroup::new();
    group.set_title(&tr("Artist gallery"));
    if gallery.is_empty() {
        group.set_description(Some(&tr("Imported artist media will appear here.")));
        return group;
    }
    let rotation = adw::ActionRow::builder().title(tr("Rotate gallery in lyrics"))
        .subtitle(tr("At each new track; fixed associations and reduced motion take priority.")).build();
    let cycling = shell.settings.current.borrow().appearance.freequency_artist_gallery_cycle.contains(identity);
    let toggle_cycle = gtk::Button::with_label(&tr(if cycling { "Disable rotation" } else { "Enable rotation" }));
    toggle_cycle.set_valign(gtk::Align::Center);
    rotation.add_suffix(&toggle_cycle);
    group.add(&rotation);
    let weak = Rc::downgrade(shell);
    let cycle_identity = identity.to_owned();
    toggle_cycle.connect_clicked(move |button| {
        let Some(shell) = weak.upgrade() else { return };
        let enabled = shell.settings.current.borrow().appearance.freequency_artist_gallery_cycle.contains(&cycle_identity);
        let saved = shell.settings.update_app_settings("FREEQUENCY artist gallery rotation", |settings|
            settings.appearance.set_artist_gallery_cycle(&cycle_identity, !enabled));
        if saved.is_some() {
            button.set_label(&tr(if enabled { "Enable rotation" } else { "Disable rotation" }));
            shell.player_ui.reload_freequency_artist();
        } else {
            shell.control_feedback.show_feedback_toast(tr("Could not save artist image"));
        }
    });
    let gallery = Rc::new(gallery.to_vec());
    let labels = gallery.iter().map(|entry| gallery_label(&entry.media)).collect::<Vec<_>>();
    let labels = labels.iter().map(String::as_str).collect::<Vec<_>>();
    let row = adw::ComboRow::builder().title(tr("Preview gallery media"))
        .model(&gtk::StringList::new(&labels)).build();
    group.add(&row);
    let preview = adw::ActionRow::builder().title(tr("Selected media")).build();
    let tile = crate::widgets::artwork::ArtworkTile::new(96);
    tile.set_animated(false);
    preview.add_prefix(&tile.area);
    let favorite = gtk::Button::with_label(&tr("Favorite media"));
    favorite.set_valign(gtk::Align::Center);
    preview.add_suffix(&favorite);
    group.add(&preview);

    let refresh = {
        let weak = Rc::downgrade(shell);
        let gallery = gallery.clone();
        let identity = identity.to_owned();
        let preview = preview.downgrade();
        let favorite = favorite.downgrade();
        move |row: &adw::ComboRow| {
            let (Some(shell), Some(preview), Some(favorite), Some(entry)) =
                (weak.upgrade(), preview.upgrade(), favorite.upgrade(), gallery.get(row.selected() as usize))
                else { return; };
            let candidate = match &entry.media {
                ArtistMediaOverride::Still(path) => local_candidate(path, "freequency-artist-photo"),
                ArtistMediaOverride::Motion(path) => local_candidate(path, "freequency-artist-motion"),
                ArtistMediaOverride::Automatic => None,
            };
            let available = candidate.is_some();
            let binding = candidate.and_then(|candidate| serde_json::to_vec(&vec![candidate]).ok()).unwrap_or_default();
            shell.artwork.bind_artwork_tile(&tile, ArtworkBinding::opaque(&binding), 96);
            preview.set_subtitle(&if available { gallery_label(&entry.media) } else { tr("Media file unavailable") });
            preview.set_tooltip_text(match &entry.media {
                ArtistMediaOverride::Still(path) | ArtistMediaOverride::Motion(path) => Some(path.as_str()),
                ArtistMediaOverride::Automatic => None,
            });
            let current = shell.settings.current.borrow().appearance.artist_gallery(&identity);
            let starred = current.iter().any(|item| item.media == entry.media && item.favorite);
            favorite.set_label(&if starred { tr("Unfavorite media") } else { tr("Favorite media") });
        }
    };
    refresh(&row);
    row.connect_selected_notify(refresh);
    let weak = Rc::downgrade(shell);
    let row_weak = row.downgrade();
    let identity = identity.to_owned();
    favorite.connect_clicked(move |button| {
        let (Some(shell), Some(row)) = (weak.upgrade(), row_weak.upgrade()) else { return; };
        let Some(entry) = gallery.get(row.selected() as usize) else { return; };
        let starred = shell.settings.current.borrow().appearance.artist_gallery(&identity)
            .iter().any(|item| item.media == entry.media && item.favorite);
        let saved = shell.settings.update_app_settings("FREEQUENCY artist gallery favorite", |settings|
            settings.appearance.set_artist_gallery_favorite(&identity, &entry.media, !starred));
        if saved.is_some() {
            button.set_label(&if starred { tr("Favorite media") } else { tr("Unfavorite media") });
        } else {
            shell.control_feedback.show_feedback_toast(tr("Could not save artist image"));
        }
    });
    group
}

/// Selectively associate the principal assets with a surface. Choices store
/// references rather than copying files, and remain valid if the principal
/// asset is subsequently replaced. An explicit Automatic is non-destructive.
pub(crate) fn open_media_manager(shell: &Rc<Shell>, uri: &str, album_artist: bool, artist: &str) {
    use localization::tr;
    let identity = key(uri, album_artist);
    let (principal_still, principal_motion, previous, gallery) = {
        let settings = shell.settings.current.borrow();
        let appearance = &settings.appearance;
        (appearance.freequency_artist_images.get(&identity).cloned(),
            appearance.freequency_artist_motion_images.get(&identity).cloned(),
            appearance.freequency_artist_media_areas.get(&identity).cloned().unwrap_or_default(),
            appearance.artist_gallery(&identity))
    };
    let dialog = adw::Dialog::builder().title(tr("Artist media manager"))
        .content_width(560).content_height(410).build();
    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&adw::HeaderBar::new());
    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_margin_top(12);
    content.set_margin_bottom(12);
    content.set_margin_start(12);
    content.set_margin_end(12);
    let group = adw::PreferencesGroup::new();
    group.set_title(artist);
    group.set_description(Some(&tr("Choose the media independently for each artist surface.")));
    let mut rows = Vec::new();
    for (area, title) in ArtistMediaArea::ALL.into_iter().zip(["Library", "Artist page", "Lyrics"]) {
        let initial = previous.get(&area).cloned();
        let mut choices = vec![(None, tr("Follow principal artist media")),
            (Some(ArtistMediaOverride::Automatic), tr("Use automatic artist image"))];
        if let Some(path) = &principal_still {
            choices.push((Some(ArtistMediaOverride::Still(path.clone())), tr("Use principal still image")));
        }
        if let Some(path) = &principal_motion {
            choices.push((Some(ArtistMediaOverride::Motion(path.clone())), tr("Use principal animation")));
        }
        // Previously assigned assets are reusable even after changing the
        // principal image. Do not scan directories or duplicate files.
        for entry in &gallery {
            let media = &entry.media;
            // The merged gallery is unique; only the already-listed principal assets can duplicate it.
            let already_listed = match media {
                ArtistMediaOverride::Still(path) => principal_still.as_ref() == Some(path),
                ArtistMediaOverride::Motion(path) => principal_motion.as_ref() == Some(path),
                ArtistMediaOverride::Automatic => true,
            };
            if already_listed { continue; }
            let mut label = gallery_label(media);
            if entry.favorite { label = format!("★ {label}"); }
            choices.push((Some(media.clone()), localization::tr_with("Assigned media: {name}", &[("name", label.as_str())])));
        }
        let labels = choices.iter().map(|(_, label)| label.as_str()).collect::<Vec<_>>();
        let model = gtk::StringList::new(&labels);
        let row = adw::ComboRow::builder().title(tr(title)).model(&model).build();
        row.set_selected(choices.iter().position(|(choice, _)| *choice == initial).unwrap_or(0) as u32);
        group.add(&row);
        rows.push((area, initial, choices, row));
    }
    let gallery_host = gtk::Box::new(gtk::Orientation::Vertical, 0);
    gallery_host.append(&gallery_group(shell, &identity, &gallery));
    content.append(&gallery_host);
    let zone = gtk::Box::new(gtk::Orientation::Vertical, 6);
    zone.add_css_class("card");
    let drop_label = gtk::Label::new(Some(&tr("Drop one supported local image or video.")));
    drop_label.set_wrap(true);
    drop_label.set_margin_top(12);
    drop_label.set_margin_bottom(12);
    zone.append(&drop_label);
    content.append(&zone);
    content.append(&group);
    let rows = Rc::new(RefCell::new(rows));
    let drop_rows = rows.clone();
    let drop_identity = identity.clone();
    install_gallery_drop(shell, &dialog, identity.clone(), &zone, move |shell, media| {
        let gallery = shell.settings.current.borrow().appearance.artist_gallery(&drop_identity);
        if let Some(child) = gallery_host.first_child() { gallery_host.remove(&child); }
        gallery_host.append(&gallery_group(shell, &drop_identity, &gallery));
        // Keep already staged choices and append the new reference without resetting the rows.
        for (_, _, choices, row) in drop_rows.borrow_mut().iter_mut() {
            if choices.iter().any(|(choice, _)| choice.as_ref() == Some(&media)) { continue; }
            let label = gallery_label(&media);
            let label = localization::tr_with("Assigned media: {name}", &[("name", label.as_str())]);
            if let Some(model) = row.model().and_downcast::<gtk::StringList>() {
                choices.push((Some(media.clone()), label.clone()));
                model.append(&label);
            }
        }
    });
    let hint = gtk::Label::new(Some(&tr("Artist motion follows the global performance setting; library thumbnails stay static.")));
    hint.set_wrap(true);
    hint.set_xalign(0.0);
    hint.add_css_class("dim-label");
    content.append(&hint);
    let apply = gtk::Button::with_label(&tr("Apply"));
    apply.add_css_class("suggested-action");
    apply.set_halign(gtk::Align::End);
    content.append(&apply);
    let scroll = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never)
        .child(&content).build();
    toolbar.set_content(Some(&scroll));
    dialog.set_child(Some(&toolbar));
    let weak = Rc::downgrade(shell);
    let dialog_weak = dialog.downgrade();
    apply.connect_clicked(move |_| {
        let Some(shell) = weak.upgrade() else { return };
        // Apply only the edited areas; preserve a concurrent change elsewhere.
        let edits = rows.borrow().iter().filter_map(|(area, initial, choices, row)| {
            let choice = &choices.get(row.selected() as usize)?.0;
            (choice != initial).then(|| (*area, choice.clone()))
        }).collect::<Vec<_>>();
        if !edits.is_empty() {
            let saved = shell.settings.update_app_settings("FREEQUENCY artist media areas", |settings| {
                let remembered = settings.appearance.remember_artist_gallery(&identity);
                let all = &mut settings.appearance.freequency_artist_media_areas;
                let areas = all.entry(identity.clone()).or_default();
                let before = areas.clone();
                for (area, choice) in edits {
                    if let Some(choice) = choice { areas.insert(area, choice); }
                    else { areas.remove(&area); }
                }
                let changed = *areas != before;
                if areas.is_empty() { all.remove(&identity); }
                let stored = settings.appearance.remember_artist_gallery(&identity);
                remembered || changed || stored
            });
            if saved.is_none() {
                shell.control_feedback.show_feedback_toast(tr("Could not save artist image"));
                return;
            }
            // update_app_settings syncs the state immediately; refresh the
            // mounted surfaces here too, rather than relying on async delivery.
            shell.player_ui.reload_freequency_artist();
            shell.refresh_mounted_catalog();
        }
        if let Some(dialog) = dialog_weak.upgrade() { dialog.close(); }
    });
    ARTIST_DROP_DIALOG.with(|current| *current.borrow_mut() = Some(dialog.downgrade()));
    dialog.present(Some(&shell.chrome.window));
}

/// The framing editor is shared by all contextual docks. Changes are staged
/// until Apply; restoring defaults only touches the chosen area.
struct FramingRows {
    area: ArtistMediaArea,
    initial: ArtistMediaFraming,
    fit: adw::ComboRow,
    zoom: adw::SpinRow,
    horizontal: adw::SpinRow,
    vertical: adw::SpinRow,
    opacity: adw::SpinRow,
    blur: adw::SpinRow,
}

impl FramingRows {
    fn new(area: ArtistMediaArea, initial: ArtistMediaFraming, group: &adw::PreferencesGroup) -> Self {
        use localization::tr;
        let fit_labels = [tr("Follow default framing"), tr("Fill frame"), tr("Fit entire image")];
        let fit = adw::ComboRow::builder().title(tr("Image fit"))
            .model(&gtk::StringList::new(&fit_labels.iter().map(String::as_str).collect::<Vec<_>>())).build();
        group.add(&fit);
        let spin = |title: &'static str, min: f64, max: f64, step: f64| {
            let row = adw::SpinRow::with_range(min, max, step);
            row.set_title(&tr(title));
            group.add(&row);
            row
        };
        let zoom = spin("Zoom (%)", 100.0, 250.0, 5.0);
        let horizontal = spin("Horizontal position (%)", -100.0, 100.0, 5.0);
        let vertical = spin("Vertical position (%)", -100.0, 100.0, 5.0);
        let opacity = spin("Image opacity (%)", 10.0, 100.0, 5.0);
        let blur = spin("Image blur (px)", 0.0, 12.0, 1.0);
        let rows = Self { area, initial, fit, zoom, horizontal, vertical, opacity, blur };
        rows.set(initial);
        rows
    }

    fn set(&self, framing: ArtistMediaFraming) {
        self.fit.set_selected(match framing.fit {
            ArtistMediaFit::FollowDefault => 0,
            ArtistMediaFit::Fill => 1,
            ArtistMediaFit::Contain => 2,
        });
        self.zoom.set_value(f64::from(framing.zoom));
        self.horizontal.set_value(f64::from(framing.horizontal));
        self.vertical.set_value(f64::from(framing.vertical));
        self.opacity.set_value(f64::from(framing.opacity));
        self.blur.set_value(f64::from(framing.blur));
    }

    fn value(&self) -> ArtistMediaFraming {
        ArtistMediaFraming {
            fit: match self.fit.selected() {
                1 => ArtistMediaFit::Fill,
                2 => ArtistMediaFit::Contain,
                _ => ArtistMediaFit::FollowDefault,
            },
            zoom: self.zoom.value().round() as u16,
            horizontal: self.horizontal.value().round() as i16,
            vertical: self.vertical.value().round() as i16,
            opacity: self.opacity.value().round() as u16,
            blur: self.blur.value().round() as u16,
        }.normalized()
    }
}

fn framing_preview_value(mut framing: ArtistMediaFraming, reduced_motion: bool) -> ArtistMediaFraming {
    if reduced_motion { framing.blur = 0; }
    framing
}

fn framing_preview_area(name: Option<&str>) -> ArtistMediaArea {
    match name {
        Some("artist-page") => ArtistMediaArea::ArtistPage,
        Some("lyrics") => ArtistMediaArea::Lyrics,
        _ => ArtistMediaArea::Library,
    }
}

fn open_framing(shell: &Rc<Shell>, uri: &str, album_artist: bool, artist: &str) {
    use localization::tr;
    let identity = key(uri, album_artist);
    // A transient native window can be repositioned independently of the player.
    let dialog = gtk::Window::builder().title(tr("Artist framing"))
        .transient_for(&shell.chrome.window).modal(true).destroy_with_parent(true)
        .default_width(530).default_height(660).build();
    dialog.set_titlebar(Some(&gtk::HeaderBar::new()));
    let toolbar = adw::ToolbarView::new();
    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_margin_top(12);
    content.set_margin_bottom(12);
    content.set_margin_start(12);
    content.set_margin_end(12);
    let hint = gtk::Label::new(Some(&tr("Adjust each surface independently. Original files are unchanged. Blur is disabled in reduced-motion mode.")));
    hint.set_wrap(true);
    hint.set_xalign(0.0);
    hint.add_css_class("dim-label");
    content.append(&hint);
    let mut rows = Vec::new();
    // StackSwitcher shows one area's controls. One static preview is reused,
    // without starting another animation decoder or modifying the main surfaces.
    let stack = gtk::Stack::new();
    let switcher = gtk::StackSwitcher::builder().stack(&stack).halign(gtk::Align::Center).build();
    let preview = crate::widgets::artwork::ArtworkTile::new(150);
    preview.set_animated(false);
    let preview_host = gtk::Box::new(gtk::Orientation::Vertical, 6);
    preview_host.set_margin_top(8);
    preview_host.set_margin_bottom(8);
    preview_host.append(&preview.widget());
    preview_host.append(&switcher);
    toolbar.add_top_bar(&preview_host);
    for (area, name, title) in [
        (ArtistMediaArea::Library, "library", "Library"),
        (ArtistMediaArea::ArtistPage, "artist-page", "Artist page"),
        (ArtistMediaArea::Lyrics, "lyrics", "Lyrics"),
    ] {
        let initial = shell.settings.current.borrow().appearance.artist_framing(&identity, area);
        let group = adw::PreferencesGroup::new();
        group.set_title(artist);
        let controls = Rc::new(FramingRows::new(area, initial, &group));
        let reset = gtk::Button::with_label(&tr("Reset framing"));
        reset.set_halign(gtk::Align::End);
        let page = gtk::Box::new(gtk::Orientation::Vertical, 8);
        page.append(&group);
        page.append(&reset);
        let reset_rows = controls.clone();
        reset.connect_clicked(move |_| reset_rows.set(ArtistMediaFraming::default()));
        stack.add_titled(&page, Some(name), &tr(title));
        rows.push(controls);
    }
    content.append(&stack);

    // Each control only redraws the current draft; rebinding artwork is
    // reserved for a change of area or completion of the single catalog lookup.
    let weak = Rc::downgrade(shell);
    for controls in &rows {
        let refresh = {
            let controls = Rc::downgrade(controls);
            let stack = stack.downgrade();
            let preview = preview.downgrade();
            let weak = weak.clone();
            Rc::new(move || {
                let (Some(controls), Some(stack), Some(preview), Some(shell)) =
                    (controls.upgrade(), stack.upgrade(), preview.upgrade(), weak.upgrade())
                    else { return; };
                if controls.area != framing_preview_area(stack.visible_child_name().as_deref()) { return; }
                let reduced = shell.settings.current.borrow().application.decorative_motion_reduced();
                preview.set_artist_framing(framing_preview_value(controls.value(), reduced));
            })
        };
        let update = refresh.clone();
        controls.fit.connect_selected_notify(move |_| update());
        for spin in [&controls.zoom, &controls.horizontal, &controls.vertical, &controls.opacity, &controls.blur] {
            let update = refresh.clone();
            spin.connect_value_notify(move |_| update());
        }
    }
    let original = Rc::new(RefCell::new(Vec::<u8>::new()));
    let refresh_preview = {
        let rows = rows.iter().map(Rc::downgrade).collect::<Vec<_>>();
        let stack = stack.downgrade();
        let preview = preview.downgrade();
        let original = original.clone();
        let weak = weak.clone();
        let uri = uri.to_owned();
        Rc::new(move || {
            let (Some(stack), Some(preview), Some(shell)) =
                (stack.upgrade(), preview.upgrade(), weak.upgrade()) else { return; };
            let area = framing_preview_area(stack.visible_child_name().as_deref());
            let Some(row) = rows.iter().filter_map(|row| row.upgrade()).find(|row| row.area == area)
                else { return; };
            let reduced = shell.settings.current.borrow().application.decorative_motion_reduced();
            preview.set_artist_framing(framing_preview_value(row.value(), reduced));
            let binding = binding_for(&shell, &uri, album_artist, &original.borrow(), area);
            if binding.stable_identity().is_empty() {
                shell.artwork.clear_artwork_tile(&preview);
            } else {
                shell.artwork.bind_artwork_tile(&preview, binding, 150);
            }
        })
    };
    let update = refresh_preview.clone();
    stack.connect_visible_child_name_notify(move |_| update());
    let catalog = shell.products.library.clone();
    let lookup_uri = uri.to_owned();
    let lookup = shell.products.runtime.spawn(async move {
        catalog.artist(&lookup_uri, album_artist, false, &library::ReadCancellation::new()).await.ok().flatten()
    });
    let dialog_weak = dialog.downgrade();
    let update = refresh_preview.clone();
    gtk::glib::spawn_future_local(async move {
        let artist = lookup.await.ok().flatten();
        if !dialog_weak.upgrade().is_some_and(|dialog| dialog.is_visible()) { return; }
        original.replace(artist.and_then(|artist| artist.row.artwork_binding).map(|bytes| bytes.to_vec()).unwrap_or_default());
        update();
    });
    refresh_preview();

    let apply = gtk::Button::with_label(&tr("Apply"));
    apply.add_css_class("suggested-action");
    apply.set_halign(gtk::Align::End);
    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    footer.set_halign(gtk::Align::End);
    footer.set_margin_top(8);
    footer.set_margin_bottom(8);
    footer.set_margin_end(12);
    let cancel = gtk::Button::with_label(&tr("Cancel"));
    let close = dialog.downgrade();
    cancel.connect_clicked(move |_| {
        if let Some(dialog) = close.upgrade() { dialog.close(); }
    });
    footer.append(&cancel);
    footer.append(&apply);
    toolbar.add_bottom_bar(&footer);
    let scroll = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never)
        .child(&content).build();
    toolbar.set_content(Some(&scroll));
    dialog.set_child(Some(&toolbar));
    let weak = Rc::downgrade(shell);
    let dialog_weak = dialog.downgrade();
    apply.connect_clicked(move |_| {
        // The footer owns the preview for exactly the lifetime of this window.
        let _preview = &preview;
        let Some(shell) = weak.upgrade() else { return };
        let edits = rows.iter().filter_map(|row| {
            let value = row.value();
            (value != row.initial).then_some((row.area, value))
        }).collect::<Vec<_>>();
        if !edits.is_empty() {
            let saved = shell.settings.update_app_settings("FREEQUENCY artist framing", |settings| {
                let mut changed = false;
                for (area, value) in edits {
                    changed |= settings.appearance.set_artist_framing(&identity, area, value);
                }
                changed
            });
            if saved.is_none() {
                shell.control_feedback.show_feedback_toast(tr("Could not save artist image"));
                return;
            }
            // No reload of the currently decoded artist animation, only a redraw.
            shell.player_ui.refresh_freequency_artist_photo();
            shell.refresh_mounted_catalog();
        }
        if let Some(dialog) = dialog_weak.upgrade() { dialog.close(); }
    });
    let keys = gtk::EventControllerKey::new();
    let close = dialog.downgrade();
    keys.connect_key_pressed(move |_, key, _, _| {
        if key == gtk::gdk::Key::Escape {
            if let Some(dialog) = close.upgrade() { dialog.close(); }
            gtk::glib::Propagation::Stop
        } else { gtk::glib::Propagation::Proceed }
    });
    dialog.add_controller(keys);
    dialog.present();
}

/// This action belongs only to the lyrics dock. Capture the exact track and
/// album at opening; a later playback change must not redirect edits.
pub(crate) fn append_context_action(
    shell: &Rc<Shell>, popover: &gtk::Popover, content: &gtk::Box,
    uri: &str, album_artist: bool, track: &library::TrackView,
) {
    let button = gtk::Button::from_icon_name("rufin-albums-symbolic");
    button.add_css_class("flat");
    crate::widgets::localization::bind_widget_tooltip(&button, "Track and album artist media");
    crate::widgets::localization::bind_widget_accessible_label(&button, "Track and album artist media");
    let shell = Rc::downgrade(shell);
    let popover = popover.downgrade();
    let identity = key(uri, album_artist);
    let track = track.clone();
    button.connect_clicked(move |_| {
        if let Some(popover) = popover.upgrade() { popover.popdown(); }
        if let Some(shell) = shell.upgrade() { open_context_media(&shell, &identity, &track); }
    });
    content.append(&button);
}

fn open_context_media(shell: &Rc<Shell>, identity: &str, track: &library::TrackView) {
    use localization::tr;
    let gallery = shell.settings.current.borrow().appearance.artist_gallery(identity);
    let dialog = adw::Dialog::builder().title(tr("Track and album artist media"))
        .content_width(500).content_height(320).build();
    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&adw::HeaderBar::new());
    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_margin_top(12);
    content.set_margin_bottom(12);
    content.set_margin_start(12);
    content.set_margin_end(12);
    let group = adw::PreferencesGroup::new();
    group.set_description(Some(&tr("Only the artist image in the lyrics panel changes. Track media takes priority over album and artist media.")));
    let scopes = [
        (ArtistMediaScope::Track, Some(track.media_uri.as_str()), track.metadata.title.as_str(), "Current track"),
        (ArtistMediaScope::Album, track.links.album_media_uri.as_deref(), track.metadata.album.as_str(), "Current album"),
    ];
    let mut rows = Vec::new();
    for (scope, uri, name, title) in scopes {
        let Some(uri) = uri.filter(|uri| !uri.is_empty()) else { continue };
        let initial = shell.settings.current.borrow().appearance.artist_context_media(scope, uri).cloned();
        let mut choices = vec![(None, tr("Follow broader artist media"))];
        for entry in &gallery {
            choices.push((Some(entry.media.clone()), gallery_label(&entry.media)));
        }
        // A compilation album may have a reference picked from a different artist.
        if let Some(media) = &initial
            && !choices.iter().any(|(choice, _)| choice.as_ref() == Some(media))
        {
            choices.push((Some(media.clone()), gallery_label(media)));
        }
        let labels = choices.iter().map(|(_, label)| label.as_str()).collect::<Vec<_>>();
        let row = adw::ComboRow::builder().title(tr(title)).subtitle(name).use_markup(false)
            .model(&gtk::StringList::new(&labels)).build();
        row.set_selected(choices.iter().position(|(choice, _)| *choice == initial).unwrap_or(0) as u32);
        group.add(&row);
        rows.push((scope, uri.to_owned(), initial, choices, row));
    }
    content.append(&group);
    let apply = gtk::Button::with_label(&tr("Apply"));
    apply.add_css_class("suggested-action");
    apply.set_halign(gtk::Align::End);
    content.append(&apply);
    let scroll = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never)
        .child(&content).build();
    toolbar.set_content(Some(&scroll));
    dialog.set_child(Some(&toolbar));
    let weak = Rc::downgrade(shell);
    let dialog_weak = dialog.downgrade();
    apply.connect_clicked(move |_| {
        let Some(shell) = weak.upgrade() else { return };
        let edits = rows.iter().filter_map(|(scope, uri, initial, choices, row)| {
            let choice = &choices.get(row.selected() as usize)?.0;
            (choice != initial).then(|| (*scope, uri.clone(), choice.clone()))
        }).collect::<Vec<_>>();
        if !edits.is_empty() {
            let saved = shell.settings.update_app_settings("FREEQUENCY lyrics context media", |settings| {
                let mut changed = false;
                for (scope, uri, media) in edits {
                    changed |= settings.appearance.set_artist_context_media(scope, &uri, media);
                }
                changed
            });
            if saved.is_none() {
                shell.control_feedback.show_feedback_toast(tr("Could not save artist image"));
                return;
            }
            shell.player_ui.reload_freequency_artist();
        }
        if let Some(dialog) = dialog_weak.upgrade() { dialog.close(); }
    });
    dialog.present(Some(&shell.chrome.window));
}

/// Context-menu entry for lists and compact grids with occupied cover corners.
pub(crate) fn present_media_dock(
    shell: &Rc<Shell>, anchor: &gtk::Widget, uri: &str, album_artist: bool, artist: &str,
) {
    if !anchor.is_mapped() { return; }
    let popup = gtk::Popover::new();
    popup.set_parent(anchor);
    popup.set_position(gtk::PositionType::Top);
    popup.add_css_class("freequency-artist-media-dock");
    popup.set_child(Some(&media_dock_content(shell, &popup, uri, album_artist, artist)));
    popup.connect_closed(|popup| {
        if popup.parent().is_some() { popup.unparent(); }
    });
    popup.popup();
}

/// Build the same compact contextual controls for every artist surface.
/// All actions use the original import/search/cache path, never a second store.
pub(crate) fn media_dock_content(
    shell: &Rc<Shell>, popover: &gtk::Popover, uri: &str, album_artist: bool, artist: &str,
) -> gtk::Box {
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    content.set_margin_top(6);
    content.set_margin_bottom(6);
    content.set_margin_start(6);
    content.set_margin_end(6);
    let actions = [
        ("rufin-image-x-generic-symbolic", "Select artist image", true),
        ("rufin-video-x-generic-symbolic", "Select artist animation or video", true),
        ("rufin-search-symbolic", "Search images on the web", true),
        ("rufin-view-refresh-symbolic", "Remove artist image", has_custom(shell, uri, album_artist)),
        ("rufin-preferences-system-symbolic", "Artist media manager", true),
        ("rufin-edit-clear-symbolic", "Remove artist animation or video", has_motion(shell, uri, album_artist)),
        ("rufin-zoom-fit-best-symbolic", "Artist framing", true),
    ];
    for (index, (icon, title, visible)) in actions.into_iter().enumerate() {
        if !visible { continue; }
        let button = gtk::Button::from_icon_name(icon);
        button.add_css_class("flat");
        crate::widgets::localization::bind_widget_tooltip(&button, title);
        crate::widgets::localization::bind_widget_accessible_label(&button, title);
        let weak = Rc::downgrade(shell);
        let popup = popover.downgrade();
        let uri = uri.to_owned();
        let artist = artist.to_owned();
        button.connect_clicked(move |_| {
            if let Some(popup) = popup.upgrade() { popup.popdown(); }
            let Some(shell) = weak.upgrade() else { return };
            match index {
                0 => choose(&shell, &uri, album_artist),
                1 => choose_motion(&shell, &uri, album_artist),
                2 => super::artist_web::open(&shell, &uri, album_artist, &artist),
                3 => reset(&shell, &uri, album_artist),
                4 => open_media_manager(&shell, &uri, album_artist, &artist),
                5 => reset_motion(&shell, &uri, album_artist),
                6 => open_framing(&shell, &uri, album_artist, &artist),
                _ => {}
            }
        });
        content.append(&button);
    }
    content
}

#[cfg(test)]
mod tests {
    fn hex_bytes(hex: &str) -> Vec<u8> {
        hex.as_bytes().chunks_exact(2)
            .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
            .collect()
    }

    #[test]
    fn freequency_artist_media_framing_preview_is_area_local_and_non_destructive() {
        use super::*;
        let draft = ArtistMediaFraming { zoom: 160, blur: 8, horizontal: 30, ..Default::default() };
        assert_eq!(framing_preview_value(draft, false), draft);
        let projected = framing_preview_value(draft, true);
        assert_eq!(projected.blur, 0);
        assert_eq!(projected.zoom, 160);
        assert_eq!(draft.blur, 8);
        assert_eq!(framing_preview_area(Some("lyrics")), ArtistMediaArea::Lyrics);
        assert_eq!(framing_preview_area(Some("artist-page")), ArtistMediaArea::ArtistPage);
        assert_eq!(framing_preview_area(None), ArtistMediaArea::Library);
    }

    #[test]
    fn freequency_artist_media_import_real_lossless_webp_and_rejects_corrupt_data() {
        use super::*;
        let directory = tempfile::tempdir().unwrap();
        let still = directory.path().join("still.webp");
        let renamed = directory.path().join("still.png");
        let corrupt = directory.path().join("fake.webp");
        // A 1024×1024 lossless WebP, including the original regression size.
        let bytes = hex_bytes("5249464650000000574542505650384c430000002fffc3ff0007d08d4675acff018140b2bff90445f43fe33ffff9cf7ffef39ffffce73ffff9cf7ffef39ffffce73ffff9cf7ffef39ffffce73ffff9cf7ffef39ffffcdf00");
        std::fs::write(&still, &bytes).unwrap();
        std::fs::write(&renamed, &bytes).unwrap();
        std::fs::write(&corrupt, b"RIFFinvalid WEBP").unwrap();
        assert!(matches!(prepare_gallery_drop(still.clone(), GalleryDropKind::MaybeAnimated),
            Ok(PreparedGalleryDrop::Still(path)) if path == still));
        assert!(matches!(prepare_gallery_drop(renamed.clone(), GalleryDropKind::Still),
            Ok(PreparedGalleryDrop::Still(path)) if path == renamed));
        assert!(matches!(prepare_gallery_drop(corrupt, GalleryDropKind::MaybeAnimated),
            Err(MotionImportError::InvalidImage)));
        assert_eq!(std::fs::read(still).unwrap(), bytes);
    }

    #[test]
    fn recognizes_real_animated_gif_and_webp_and_rejects_invalid_input() {
        let directory = tempfile::tempdir().unwrap();
        let gif = directory.path().join("test.gif");
        let webp = directory.path().join("test.webp");
        let fake = directory.path().join("fake.gif");
        std::fs::write(&gif, hex_bytes("47494638396102000200810000ff000000000000000000000021ff0b4e45545343415045322e30030100000021f904000a0000002c00000000020002000008060001080410100021f904010a0001002c0000000002000200810000ff0000000000000000000806000108041010003b")).unwrap();
        std::fs::write(&webp, hex_bytes("524946468400000057454250565038580a00000002000000010000010000414e494d06000000000000000000414e4d4628000000000000000000010000010000640000025650384c0f0000002f014000000710fd8ffe0722a2ff0100414e4d4628000000000000000000010000010000640000005650384c0f0000002f014000000710d1fffe0722a2ff0100")).unwrap();
        std::fs::write(&fake, b"GIF89a invalid").unwrap();
        assert!(super::valid_motion(&gif));
        assert!(super::valid_motion(&webp));
        assert!(matches!(super::prepare_gallery_drop(webp.clone(), super::GalleryDropKind::Still),
            Ok(super::PreparedGalleryDrop::Motion(super::PreparedMotion::Original(path))) if path == webp));
        assert!(!super::valid_motion(&fake));
        assert!(!super::valid_motion(&directory.path().join("missing.gif")));
    }

    #[test]
    fn artist_motion_video_import_mp4_and_webm() {
        use std::time::Duration;
        let directory = tempfile::tempdir().unwrap();
        for (name, source) in [
            ("artist-motion.mp4", include_bytes!("../../tests/fixtures/artist-motion.mp4").as_slice()),
            ("artist-motion.webm", include_bytes!("../../tests/fixtures/artist-motion.webm").as_slice()),
        ] {
            let path = directory.path().join(name);
            std::fs::write(&path, source).unwrap();
            let animation = audio_processing::artist_motion_webp(&path).unwrap();
            assert!(animation.len() <= super::IMAGE_LIMIT as usize);
            let derived = directory.path().join(format!("{name}.webp"));
            std::fs::write(&derived, &animation).unwrap();
            assert!(super::valid_motion(&derived));
            assert_eq!(std::fs::read(&path).unwrap(), source);
            let mut decoder = rufin_core::artwork::Animation::new(animation.into(), 128)
                .unwrap().unwrap();
            let first = decoder.next_frame().unwrap().unwrap();
            assert_eq!(first.duration, Duration::from_millis(50));
            let mut different = false;
            let mut looped = false;
            // Both fixtures are one second; the WebM audio stream adds a
            // small padding interval. Within two seconds the first frame
            // must reappear and the animation must have genuinely moved.
            for _ in 0..40 {
                let next = decoder.next_frame().unwrap().unwrap();
                assert_eq!(next.duration, Duration::from_millis(50));
                if next.pixels.as_ref() != first.pixels.as_ref() {
                    different = true;
                } else if different {
                    looped = true;
                }
            }
            assert!(different && looped, "{name}: animation should move and loop");
        }
    }

    #[test]
    fn artist_motion_video_import_rejects_long_and_invalid_files() {
        let directory = tempfile::tempdir().unwrap();
        let long = directory.path().join("long.webm");
        std::fs::write(&long, include_bytes!("../../tests/fixtures/artist-motion-too-long.webm")).unwrap();
        assert!(matches!(audio_processing::artist_motion_webp(&long),
            Err(audio_processing::ArtistMotionError::TooLong)));
        let corrupt = directory.path().join("bad.mp4");
        std::fs::write(&corrupt, b"not a video").unwrap();
        assert!(matches!(audio_processing::artist_motion_webp(&corrupt),
            Err(audio_processing::ArtistMotionError::InvalidFile)));
    }

    #[test]
    fn freequency_artist_media_drop_accepts_only_supported_local_media_types() {
        use super::*;
        assert_eq!(gallery_drop_kind(Path::new("photo.PNG")), Some(GalleryDropKind::Still));
        assert_eq!(gallery_drop_kind(Path::new("animated.WebP")), Some(GalleryDropKind::MaybeAnimated));
        assert_eq!(gallery_drop_kind(Path::new("clip.MP4")), Some(GalleryDropKind::Video));
        for path in ["song.flac", "music.mp3", "playlist.m3u", "image.png.exe", "directory"] {
            assert_eq!(gallery_drop_kind(Path::new(path)), None);
        }
        let directory = tempfile::tempdir().unwrap();
        let invalid = directory.path().join("directory.png");
        std::fs::create_dir(&invalid).unwrap();
        assert!(matches!(prepare_gallery_drop(invalid, GalleryDropKind::Still), Err(MotionImportError::InvalidImage)));
        assert!(matches!(prepare_gallery_drop(directory.path().join("missing.webp"),
            GalleryDropKind::MaybeAnimated), Err(MotionImportError::InvalidImage)));
    }

    #[test]
    fn freequency_artist_media_context_candidates_skip_missing_and_disabled_motion() {
        use super::*;
        let directory = tempfile::tempdir().unwrap();
        let motion = directory.path().join("motion.webp");
        let still = directory.path().join("still.webp");
        // This test exercises reference resolution, not the decoder.
        std::fs::write(&motion, b"motion").unwrap();
        std::fs::write(&still, b"still").unwrap();
        let context = LyricsMediaContext {
            media: vec![ArtistMediaOverride::Still(directory.path().join("missing.webp").to_string_lossy().into_owned()),
                ArtistMediaOverride::Motion(motion.to_string_lossy().into_owned()),
                ArtistMediaOverride::Still(still.to_string_lossy().into_owned())],
            cover: Vec::new(), rotation: None,
        };
        let allowed = contextual_candidates(&context, true);
        assert_eq!(allowed.len(), 2);
        assert!(allowed[0].1);
        let static_only = contextual_candidates(&context, false);
        assert_eq!(static_only.len(), 1);
        assert!(!static_only[0].1);
    }

    #[test]
    fn freequency_artist_media_gallery_rotation_wraps_and_starts_safely() {
        use super::*;
        let a = ArtistMediaOverride::Still("a.webp".into());
        let b = ArtistMediaOverride::Motion("b.webp".into());
        let gallery = vec![ArtistMediaGalleryEntry { media: a.clone(), favorite: true },
            ArtistMediaGalleryEntry { media: b.clone(), favorite: false }];
        assert_eq!(next_gallery_media(&gallery, None), Some(a.clone()));
        assert_eq!(next_gallery_media(&gallery, Some(&a)), Some(b.clone()));
        assert_eq!(next_gallery_media(&gallery, Some(&b)), Some(a));
        assert_eq!(next_gallery_media(&[], None), None);
    }

    #[test]
    fn freequency_artist_media_area_selection_preserves_independent_fallbacks() {
        use super::*;
        let mut appearance = AppearancePreferences::default();
        let identity = key("artist-uri", false);
        appearance.freequency_artist_images.insert(identity.clone(), "main.webp".into());
        appearance.freequency_artist_motion_images.insert(identity.clone(), "motion.webp".into());
        let paths = |appearance: &AppearancePreferences, area, enabled| {
            media_paths(appearance, &identity, area, enabled)
                .into_iter().map(|(path, _)| path.to_owned()).collect::<Vec<_>>()
        };
        assert_eq!(paths(&appearance, ArtistMediaArea::Library, true), vec!["main.webp"]);
        assert_eq!(paths(&appearance, ArtistMediaArea::ArtistPage, true), vec!["motion.webp", "main.webp"]);
        appearance.freequency_artist_media_areas.entry(identity.clone()).or_default()
            .insert(ArtistMediaArea::Lyrics, ArtistMediaOverride::Still("lyrics.webp".into()));
        assert_eq!(paths(&appearance, ArtistMediaArea::Lyrics, true), vec!["lyrics.webp", "main.webp"]);
        assert_eq!(paths(&appearance, ArtistMediaArea::ArtistPage, true), vec!["motion.webp", "main.webp"]);
        appearance.freequency_artist_media_areas.get_mut(&identity).unwrap()
            .insert(ArtistMediaArea::Lyrics, ArtistMediaOverride::Motion("other.webp".into()));
        assert_eq!(paths(&appearance, ArtistMediaArea::Lyrics, false), vec!["main.webp"]);
        appearance.freequency_artist_media_areas.get_mut(&identity).unwrap()
            .insert(ArtistMediaArea::Library, ArtistMediaOverride::Automatic);
        assert!(paths(&appearance, ArtistMediaArea::Library, true).is_empty());
    }

    #[test]
    fn keeps_existing_artist_photo_preference_keys() {
        assert_eq!(super::key("artist-uri", false), "artist:artist-uri");
        assert_eq!(super::key("artist-uri", true), "album-artist:artist-uri");
    }
}
