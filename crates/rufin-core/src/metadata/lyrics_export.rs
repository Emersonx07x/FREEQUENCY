//! Explicit exact-copy export. Never use the source's metadata save path.
use std::{io::{self, Write}, path::Path};

pub fn export_lyrics_draft(path: &Path, text: &str) -> io::Result<()> {
    if text.len() > ::lyrics::LOCAL_BILINGUAL_MAX_BYTES {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Lyrics are too large to export"));
    }
    let extension = ::lyrics::lyrics_text_format(text).extension().ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidInput, "No lyrics to export")
    })?;
    if !path.extension().and_then(|value| value.to_str())
        .is_some_and(|value| value.eq_ignore_ascii_case(extension))
    {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Filename must match the lyric format"));
    }
    let parent = path.parent().filter(|parent| !parent.as_os_str().is_empty())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Choose a destination folder"))?;
    // A new file only: even an existing sidecar or a file created while the
    // dialog was open must not be overwritten, including symlinks.
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    temp.write_all(text.as_bytes())?;
    temp.as_file().sync_all()?;
    temp.persist_noclobber(path).map_err(|error| error.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freequency_local_lyrics_export_is_exact_and_never_overwrites() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("draft.lrc");
        let draft = "[offset:+120]\r\n[00:01.000]A\r\n";
        export_lyrics_draft(&path, draft).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), draft.as_bytes());
        assert!(export_lyrics_draft(&path, "[00:03.000]B").is_err());
        assert_eq!(std::fs::read(&path).unwrap(), draft.as_bytes());
        let wrong = folder.path().join("draft.txt");
        assert!(export_lyrics_draft(&wrong, draft).is_err());
        assert!(!wrong.exists());
        assert!(export_lyrics_draft(&wrong, " ").is_err());
    }

    #[test]
    fn freequency_local_lyrics_export_preserves_plain_and_ttml_text() {
        let folder = tempfile::tempdir().unwrap();
        for (name, text) in [
            ("a.txt", " A\nB\n"),
            ("b.ttml", "<tt><body/></tt>"),
        ] {
            let path = folder.path().join(name);
            export_lyrics_draft(&path, text).unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), text.as_bytes());
        }
    }
}
