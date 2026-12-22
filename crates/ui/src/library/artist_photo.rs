//! FREEQUENCY's artist photo override. Use the existing per-artist preference
//! and native artwork pipeline; never modify album covers or music files.
use crate::shell::shell::Shell;
use adw::prelude::*;
use library::{ArtistRow, ArtworkCandidate, ArtworkImage, SourceId};
use rufin_core::artwork::ArtworkBinding;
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
        row.artwork_binding.as_deref().unwrap_or_default(), false)
}

pub(crate) fn motion_binding(shell: &Shell, row: &ArtistRow) -> ArtworkBinding {
    binding_for(shell, &row.media_uri, row.album_artist,
        row.artwork_binding.as_deref().unwrap_or_default(), true)
}

pub(crate) fn binding_for(
    shell: &Shell, uri: &str, album_artist: bool, original: &[u8], allow_motion: bool,
) -> ArtworkBinding {
    let identity = key(uri, album_artist);
    let enabled = allow_motion && motion_enabled(shell);
    let settings = shell.settings.current.borrow();
    let mut candidates: Vec<ArtworkCandidate> = serde_json::from_slice(original).unwrap_or_default();
    let original_count = candidates.len();
    // Insert still first, then motion. A missing/corrupt motion file falls
    // back to the still photo and finally to the catalog image.
    if let Some(candidate) = settings.appearance.freequency_artist_images.get(&identity)
        .and_then(|path| local_candidate(path, "freequency-artist-photo"))
    {
        candidates.insert(0, candidate);
    }
    if enabled
        && let Some(candidate) = settings.appearance.freequency_artist_motion_images.get(&identity)
            .and_then(|path| local_candidate(path, "freequency-artist-motion"))
    {
        candidates.insert(0, candidate);
    }
    if candidates.len() == original_count {
        return ArtworkBinding::opaque(original);
    }
    serde_json::to_vec(&candidates)
        .map(|bytes| ArtworkBinding::opaque(&bytes))
        .unwrap_or_else(|_| ArtworkBinding::opaque(original))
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
    let builder = crate::ui_resource::builder("preferences/dialogs/image_chooser.ui");
    crate::objects!(builder, "preferences/dialogs/image_chooser.ui", { image_chooser: gtk::FileDialog });
    image_chooser.set_title(&localization::tr("Select artist image"));
    let weak = Rc::downgrade(shell);
    let window = shell.chrome.window.clone();
    let identity = key(uri, album_artist);
    gtk::glib::spawn_future_local(async move {
        let Ok(file) = image_chooser.open_future(Some(&window)).await else { return };
        let Some(shell) = weak.upgrade() else { return };
        let Some(path) = file.path() else {
            shell.control_feedback.show_feedback_toast(
                localization::tr("Choose a local image file."),
            );
            return;
        };
        if std::fs::metadata(&path).map_or(true, |m| !m.is_file() || m.len() > IMAGE_LIMIT)
            || gtk::gdk::Texture::from_file(&file).is_err()
        {
            shell.control_feedback.show_feedback_toast(
                localization::tr("Invalid image or image larger than 32 MB."),
            );
            return;
        }
        // Keep the existing reference-based preference format, including
        // images chosen by earlier releases. A missing file uses automatic art.
        let path = path.to_string_lossy().into_owned();
        let _ = shell.settings.update_app_settings("FREEQUENCY artist photo", |settings| {
            settings.appearance.freequency_artist_images
                .insert(identity.clone(), path.clone()).as_ref() != Some(&path)
        });
        shell.player_ui.reload_freequency_artist();
        shell.refresh_mounted_catalog();
    });
}

/// Validate actual GIF/WebP animation data rather than trusting the suffix.
fn valid_motion(path: &std::path::Path) -> bool {
    use std::io::Read;
    let Ok(file) = std::fs::File::open(path) else { return false };
    if !file.metadata().is_ok_and(|m| m.is_file() && m.len() <= IMAGE_LIMIT) {
        return false;
    }
    let mut bytes = Vec::new();
    if file.take(IMAGE_LIMIT + 1).read_to_end(&mut bytes).is_err()
        || bytes.len() as u64 > IMAGE_LIMIT
        || !(bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a")
            || (bytes.starts_with(b"RIFF") && bytes.get(8..12).is_some_and(|signature| signature == b"WEBP")))
    {
        return false;
    }
    let Ok(Some(mut animation)) = rufin_core::artwork::Animation::new(bytes.into(), 128)
        else { return false };
    matches!(animation.next_frame(), Ok(Some(_)))
        && matches!(animation.next_frame(), Ok(Some(_)))
}

pub(crate) fn choose_motion(shell: &Rc<Shell>, uri: &str, album_artist: bool) {
    let filter = gtk::FileFilter::new();
    filter.set_name(Some("GIF / WebP"));
    for pattern in ["*.gif", "*.GIF", "*.webp", "*.WEBP"] {
        filter.add_pattern(pattern);
    }
    let filters = gtk::gio::ListStore::new::<gtk::FileFilter>();
    filters.append(&filter);
    let dialog = gtk::FileDialog::builder()
        .title(localization::tr("Select animated artist image"))
        .build();
    dialog.set_filters(Some(&filters));
    dialog.set_default_filter(Some(&filter));
    let weak = Rc::downgrade(shell);
    let window = shell.chrome.window.clone();
    let identity = key(uri, album_artist);
    gtk::glib::spawn_future_local(async move {
        let Ok(file) = dialog.open_future(Some(&window)).await else { return };
        let Some(path) = file.path() else { return };
        let Some(shell) = weak.upgrade() else { return };
        let check = path.clone();
        let task = shell.products.runtime.spawn(async move {
            tokio::task::spawn_blocking(move || valid_motion(&check)).await.unwrap_or(false)
        });
        drop(shell);
        let valid = task.await.unwrap_or(false);
        let Some(shell) = weak.upgrade() else { return };
        if !valid {
            shell.control_feedback.show_feedback_toast(
                localization::tr("Choose an animated GIF or WebP up to 32 MB."),
            );
            return;
        }
        let path = path.to_string_lossy().into_owned();
        let _ = shell.settings.update_app_settings("FREEQUENCY artist motion", |settings| {
            settings.appearance.freequency_artist_motion_images
                .insert(identity.clone(), path.clone()).as_ref() != Some(&path)
        });
        shell.player_ui.reload_freequency_artist();
        shell.refresh_mounted_catalog();
    });
}

pub(crate) fn reset_motion(shell: &Rc<Shell>, uri: &str, album_artist: bool) {
    let identity = key(uri, album_artist);
    let _ = shell.settings.update_app_settings("FREEQUENCY artist motion", |settings| {
        settings.appearance.freequency_artist_motion_images.remove(&identity).is_some()
    });
    shell.player_ui.reload_freequency_artist();
    shell.refresh_mounted_catalog();
}

pub(crate) fn reset(shell: &Rc<Shell>, uri: &str, album_artist: bool) {
    let identity = key(uri, album_artist);
    let _ = shell.settings.update_app_settings("FREEQUENCY artist photo", |settings| {
        settings.appearance.freequency_artist_images.remove(&identity).is_some()
    });
    shell.player_ui.reload_freequency_artist();
    shell.refresh_mounted_catalog();
}

#[cfg(test)]
mod tests {
    fn hex_bytes(hex: &str) -> Vec<u8> {
        hex.as_bytes().chunks_exact(2)
            .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
            .collect()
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
        assert!(!super::valid_motion(&fake));
        assert!(!super::valid_motion(&directory.path().join("missing.gif")));
    }

    #[test]
    fn keeps_existing_artist_photo_preference_keys() {
        assert_eq!(super::key("artist-uri", false), "artist:artist-uri");
        assert_eq!(super::key("artist-uri", true), "album-artist:artist-uri");
    }
}
