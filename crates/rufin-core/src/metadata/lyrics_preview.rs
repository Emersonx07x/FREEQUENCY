//! Read-only presentation of the editor's two local text drafts.
use ::lyrics::{LyricsDocument, LyricsRole, companion_lines, lyrics_from_edited_text};

/// Limit only this synchronous preview, not the underlying editor or its save.
const MAX_PREVIEW_BYTES: usize = 64 * 1024;
const MAX_PREVIEW_LINES: usize = 2_000;
const MAX_PREVIEW_TAGS: usize = 4_096;
const MAX_ESTIMATED_EXPANSION: usize = 2 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LyricsDraftPreviewError {
    Large,
    Invalid,
}

#[derive(Debug, PartialEq, Eq)]
pub struct LyricsDraftPreview {
    pub original: Vec<String>,
    pub translated: Vec<String>,
    pub paired: Vec<(String, Option<String>)>,
    pub unpaired_translation: bool,
    pub instrumental: bool,
    pub original_error: Option<LyricsDraftPreviewError>,
    pub translation_error: Option<LyricsDraftPreviewError>,
}

fn document(text: &str) -> Result<(Option<LyricsDocument>, bool), LyricsDraftPreviewError> {
    if text.len() > MAX_PREVIEW_BYTES
        || text.lines().count() > MAX_PREVIEW_LINES
        || text.bytes().filter(|byte| matches!(*byte, b'[' | b'<')).count() > MAX_PREVIEW_TAGS
    {
        return Err(LyricsDraftPreviewError::Large);
    }
    // A single line with many repeated timestamps can expand into many copies.
    let estimated = text.lines().fold(0_usize, |sum, line| {
        let tags = line.bytes().filter(|byte| matches!(*byte, b'[' | b'<')).count();
        sum.saturating_add(line.len().saturating_mul(tags.saturating_add(1)))
    });
    if estimated > MAX_ESTIMATED_EXPANSION {
        return Err(LyricsDraftPreviewError::Large);
    }
    if text.trim().is_empty() {
        return Ok((None, false));
    }
    let bundle = lyrics_from_edited_text(text).ok_or(LyricsDraftPreviewError::Invalid)?;
    if bundle.is_instrumental() {
        return Ok((None, true));
    }
    let [doc] = bundle.documents() else {
        return Err(LyricsDraftPreviewError::Invalid);
    };
    if doc.role != LyricsRole::Original {
        return Err(LyricsDraftPreviewError::Invalid);
    }
    if doc.lines.len() > MAX_PREVIEW_LINES {
        return Err(LyricsDraftPreviewError::Large);
    }
    Ok((Some(doc.clone()), false))
}

/// Use the same LRC parser and line matching as lyric presentation. Never
/// modify, fetch or save any text, and never consult the current playback item.
pub fn lyrics_draft_preview(
    original: &str,
    translation: &str,
) -> LyricsDraftPreview {
    let original = document(original);
    let translation = document(translation);
    let original_error = original.as_ref().err().copied();
    let translation_error = translation.as_ref().err().copied();
    let (original_doc, instrumental) = original.unwrap_or((None, false));
    let (translation_doc, _) = translation.unwrap_or((None, false));
    let lines = |doc: Option<&LyricsDocument>| {
        doc.map_or_else(Vec::new, |doc| {
            doc.lines.iter().map(|line| line.text.clone()).collect()
        })
    };
    let original = lines(original_doc.as_ref());
    let translated = lines(translation_doc.as_ref());
    let paired = original_doc.as_ref().map_or_else(Vec::new, |doc| {
        let companions = companion_lines(doc, translation_doc.as_ref());
        doc.lines.iter().zip(companions).map(|(line, companion)| {
            (line.text.clone(), companion.map(|line| line.text.clone()))
        }).collect::<Vec<_>>()
    });
    let matched = paired.iter().filter(|(_, translation)| translation.is_some()).count();
    let unpaired_translation = translated.iter().filter(|line| !line.trim().is_empty()).count() > matched;
    LyricsDraftPreview {
        original, translated, paired, unpaired_translation, instrumental,
        original_error, translation_error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freequency_local_lyrics_preview_pairs_and_strips_timing_without_changing_drafts() {
        let original = "[00:01.00]A\n[00:04.00]B";
        let translation = "X\nY";
        let preview = lyrics_draft_preview(original, translation);
        assert_eq!(preview.original, ["A", "B"]);
        assert_eq!(preview.translated, ["X", "Y"]);
        assert_eq!(preview.paired, [("A".to_string(), Some("X".to_string())), ("B".to_string(), Some("Y".to_string()))]);
        assert!(!preview.unpaired_translation);
        assert_eq!(original, "[00:01.00]A\n[00:04.00]B");
    }

    #[test]
    fn freequency_local_lyrics_preview_preserves_unmatched_translation_and_bounds_work() {
        let preview = lyrics_draft_preview("A", "X\nY");
        assert_eq!(preview.translated, ["X", "Y"]);
        assert!(preview.unpaired_translation);
        assert_eq!(preview.paired, [("A".to_string(), None)]);
        let limited = lyrics_draft_preview("A", &"X".repeat(MAX_PREVIEW_BYTES + 1));
        assert_eq!(limited.translation_error, Some(LyricsDraftPreviewError::Large));
        assert_eq!(limited.original, ["A"]);
        let repeated = format!("{}{}", "[00:01.00]".repeat(500), "A".repeat(10_000));
        assert_eq!(lyrics_draft_preview(&repeated, "").original_error, Some(LyricsDraftPreviewError::Large));
        assert!(lyrics_draft_preview("", "").original.is_empty());
    }
}
