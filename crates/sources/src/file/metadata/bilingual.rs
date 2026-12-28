//! Targeted private lyric field edits. Never remap the rest of the tag through a
//! general-purpose tag serializer. The caller works on a disposable audio copy.
use std::{
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom, Write},
    path::Path,
};

use ::lofty::file::FileType;
use crate::SourceMetadataError as Error;
use super::{WORKING_COPY_PREFIX, write_error};

pub(super) const KEY: &str = "FREEQUENCY_BILINGUAL_LYRICS";
const MAX_HEADER: usize = 32 * 1024 * 1024;
const MAX_BLOCK: usize = 0xff_ffff;

fn conflict() -> Error { Error::Conflict }

fn valid_pair(text: &str) -> bool {
    lyrics::parse_local_bilingual_ttml(lyrics::LyricsOrigin::Local, text).is_some()
}

fn checked_pair(text: String) -> Result<String, Error> {
    if text.len() > lyrics::LOCAL_BILINGUAL_MAX_BYTES || !valid_pair(&text) {
        return Err(conflict());
    }
    Ok(text)
}

fn take<'a>(input: &mut &'a [u8], n: usize) -> Result<&'a [u8], Error> {
    let (value, rest) = input.split_at_checked(n).ok_or_else(conflict)?;
    *input = rest;
    Ok(value)
}

fn le_u32(input: &mut &[u8]) -> Result<usize, Error> {
    let value = take(input, 4)?;
    Ok(u32::from_le_bytes(value.try_into().map_err(|_| conflict())?) as usize)
}

fn put_le(out: &mut Vec<u8>, n: usize) -> Result<(), Error> {
    out.extend_from_slice(&u32::try_from(n).map_err(|_| conflict())?.to_le_bytes());
    Ok(())
}

fn synchsafe(bytes: &[u8]) -> Result<usize, Error> {
    if bytes.len() != 4 || bytes.iter().any(|byte| byte & 0x80 != 0) {
        return Err(conflict());
    }
    Ok(bytes.iter().fold(0usize, |value, byte| (value << 7) | usize::from(*byte)))
}

fn put_synchsafe(out: &mut Vec<u8>, n: usize) -> Result<(), Error> {
    if n > 0x0fff_ffff { return Err(conflict()); }
    out.extend([((n >> 21) & 127) as u8, ((n >> 14) & 127) as u8,
        ((n >> 7) & 127) as u8, (n & 127) as u8]);
    Ok(())
}

fn record(snapshot: &mut Option<String>, value: String) -> Result<(), Error> {
    if snapshot.is_some() { return Err(conflict()); }
    *snapshot = Some(checked_pair(value)?);
    Ok(())
}

fn flac_comment(block: &[u8], replacement: Option<&str>) -> Result<(Option<String>, Vec<u8>), Error> {
    let mut input = block;
    let vendor_len = le_u32(&mut input)?;
    take(&mut input, vendor_len)?;
    let prefix = &block[..block.len() - input.len()];
    let count = le_u32(&mut input)?;
    if count > 100_000 || count > input.len() / 4 { return Err(conflict()); }
    let mut retained = Vec::new();
    let mut snapshot = None;
    for _ in 0..count {
        let len_bytes_and_entry = input;
        let len = le_u32(&mut input)?;
        let entry = take(&mut input, len)?;
        let reserved = entry.iter().position(|byte| *byte == b'=')
            .filter(|index| entry[..*index].eq_ignore_ascii_case(KEY.as_bytes()))
            .map(|index| (&entry[..index], &entry[index + 1..]));
        if let Some((_, value)) = reserved {
            record(&mut snapshot, String::from_utf8(value.to_vec()).map_err(|_| conflict())?)?;
            if replacement.is_some() { continue; }
        }
        retained.push(&len_bytes_and_entry[..4 + len]);
    }
    // Unsupported/truncated comments are not rewritten, including unexpected trailing bytes.
    if !input.is_empty() { return Err(conflict()); }
    if replacement.is_none() { return Ok((snapshot, block.to_vec())); }
    let mut out = prefix.to_vec();
    put_le(&mut out, retained.len() + 1)?;
    for entry in retained { out.extend_from_slice(entry); }
    let text = replacement.ok_or_else(conflict)?;
    put_le(&mut out, KEY.len() + 1 + text.len())?;
    out.extend_from_slice(KEY.as_bytes());
    out.push(b'=');
    out.extend_from_slice(text.as_bytes());
    if out.len() > MAX_BLOCK { return Err(conflict()); }
    Ok((snapshot, out))
}

fn push_flac_block(out: &mut Vec<u8>, kind: u8, last: bool, block: &[u8]) -> Result<(), Error> {
    if block.len() > MAX_BLOCK { return Err(conflict()); }
    let len = (block.len() as u32).to_be_bytes();
    out.push(kind | if last { 0x80 } else { 0 });
    out.extend_from_slice(&len[1..]);
    out.extend_from_slice(block);
    if out.len() > MAX_HEADER { return Err(conflict()); }
    Ok(())
}

fn flac_header(input: &mut (impl Read + Seek), replacement: Option<&str>) -> Result<(Option<String>, Vec<u8>), Error> {
    let mut magic = [0; 4];
    input.read_exact(&mut magic).map_err(write_error)?;
    if &magic != b"fLaC" { return Err(Error::Unavailable); }
    let mut out = magic.to_vec();
    let mut snapshot = None;
    let mut seen_comment = false;
    let mut blocks = 0usize;
    loop {
        let mut header = [0; 4];
        input.read_exact(&mut header).map_err(write_error)?;
        let kind = header[0] & 0x7f;
        let last = header[0] & 0x80 != 0;
        let len = u32::from_be_bytes([0, header[1], header[2], header[3]]) as usize;
        if (blocks == 0 && (kind != 0 || len != 34)) || (blocks > 0 && kind == 0)
            || kind == 127 || out.len().saturating_add(4 + len) > MAX_HEADER {
            return Err(conflict());
        }
        blocks += 1;
        if blocks > 4096 { return Err(conflict()); }
        let mut block = vec![0; len];
        input.read_exact(&mut block).map_err(write_error)?;
        if kind == 4 {
            if seen_comment { return Err(conflict()); }
            seen_comment = true;
            let (old, updated) = flac_comment(&block, replacement)?;
            snapshot = old;
            block = updated;
        }
        let add_comment = last && !seen_comment && replacement.is_some();
        push_flac_block(&mut out, kind, last && !add_comment, &block)?;
        if add_comment {
            let mut empty = Vec::new();
            put_le(&mut empty, "FREEQUENCY".len())?;
            empty.extend_from_slice(b"FREEQUENCY");
            put_le(&mut empty, 0)?;
            let (_, comment) = flac_comment(&empty, replacement)?;
            push_flac_block(&mut out, 4, true, &comment)?;
        }
        if last { break; }
    }
    Ok((snapshot, out))
}

// ID3 encodings 0 (ISO-8859-1), 1 (UTF-16 with BOM), 2 (UTF-16BE), and 3 (UTF-8).
fn utf16(bytes: &[u8], little: bool) -> Result<String, Error> {
    if bytes.len() % 2 != 0 { return Err(conflict()); }
    let units = bytes.chunks_exact(2).map(|pair| {
        if little { u16::from_le_bytes([pair[0], pair[1]]) }
        else { u16::from_be_bytes([pair[0], pair[1]]) }
    }).collect::<Vec<_>>();
    String::from_utf16(&units).map_err(|_| conflict())
}

fn decode_text(bytes: &[u8], encoding: u8, inherited: Option<bool>) -> Result<String, Error> {
    match encoding {
        0 => Ok(bytes.iter().map(|byte| char::from(*byte)).collect()),
        3 => String::from_utf8(bytes.to_vec()).map_err(|_| conflict()),
        1 => {
            if let Some(rest) = bytes.strip_prefix(&[0xff, 0xfe]) { utf16(rest, true) }
            else if let Some(rest) = bytes.strip_prefix(&[0xfe, 0xff]) { utf16(rest, false) }
            else { utf16(bytes, inherited.ok_or_else(conflict)?) }
        }
        2 => utf16(bytes, false),
        _ => Err(conflict()),
    }
}

fn user_text(payload: &[u8]) -> Result<Option<String>, Error> {
    let (&encoding, rest) = payload.split_first().ok_or_else(conflict)?;
    let (end, separator) = match encoding {
        0 | 3 => (rest.iter().position(|byte| *byte == 0), 1),
        1 | 2 => (rest.chunks_exact(2).position(|pair| pair == [0, 0]).map(|i| i * 2), 2),
        _ => return Err(conflict()),
    };
    let end = end.ok_or_else(conflict)?;
    let description = decode_text(&rest[..end], encoding, None)?;
    if !description.eq_ignore_ascii_case(KEY) { return Ok(None); }
    let inherited = if encoding == 1 {
        if rest.starts_with(&[0xff, 0xfe]) { Some(true) }
        else if rest.starts_with(&[0xfe, 0xff]) { Some(false) }
        else { None }
    } else { None };
    let value = decode_text(&rest[end + separator..], encoding, inherited)?;
    // Only one value, no embedded NULs/multiple joined translations.
    if value.contains('\0') { return Err(conflict()); }
    Ok(Some(value))
}

fn encode_user_text(text: &str, version: u8) -> Result<Vec<u8>, Error> {
    let mut payload = Vec::new();
    if version == 3 {
        payload.extend_from_slice(&[1, 0xff, 0xfe]);
        for unit in KEY.encode_utf16().chain(std::iter::once(0)) {
            payload.extend_from_slice(&unit.to_le_bytes());
        }
        payload.extend_from_slice(&[0xff, 0xfe]);
        for unit in text.encode_utf16() { payload.extend_from_slice(&unit.to_le_bytes()); }
    } else {
        payload.push(3);
        payload.extend_from_slice(KEY.as_bytes());
        payload.push(0);
        payload.extend_from_slice(text.as_bytes());
    }
    let mut frame = b"TXXX".to_vec();
    if version == 3 {
        frame.extend_from_slice(&u32::try_from(payload.len()).map_err(|_| conflict())?.to_be_bytes());
    } else {
        put_synchsafe(&mut frame, payload.len())?;
    }
    frame.extend_from_slice(&[0, 0]);
    frame.extend_from_slice(&payload);
    Ok(frame)
}

fn mp3_header(input: &mut (impl Read + Seek), replacement: Option<&str>) -> Result<(Option<String>, Vec<u8>), Error> {
    let mut magic = [0; 10];
    input.read_exact(&mut magic).map_err(write_error)?;
    let exists = &magic[..3] == b"ID3";
    let (version, mut old) = if exists {
        // Unsynchronization, CRC/extended headers, experimental flags and footers require
        // transformations that this lossless editor intentionally does not attempt.
        if !matches!(magic[3], 3 | 4) || magic[4] != 0 || magic[5] != 0 {
            return Err(Error::Unavailable);
        }
        let size = synchsafe(&magic[6..])?;
        if size > MAX_HEADER { return Err(conflict()); }
        let mut bytes = vec![0; size];
        input.read_exact(&mut bytes).map_err(write_error)?;
        (magic[3], bytes)
    } else {
        input.seek(SeekFrom::Start(0)).map_err(write_error)?;
        (4, Vec::new())
    };
    let mut frames = Vec::new();
    let mut snapshot = None;
    let mut cursor = 0;
    while cursor < old.len() {
        let rest = &old[cursor..];
        if rest[0] == 0 {
            if rest.iter().all(|byte| *byte == 0) { break; }
            return Err(conflict());
        }
        if rest.len() < 10 || !rest[..4].iter().all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit()) {
            return Err(conflict());
        }
        let length = if version == 3 {
            u32::from_be_bytes(rest[4..8].try_into().map_err(|_| conflict())?) as usize
        } else {
            synchsafe(&rest[4..8])?
        };
        let end = 10usize.checked_add(length).filter(|n| *n <= rest.len()).ok_or_else(conflict)?;
        let frame = &rest[..end];
        if &frame[..4] == b"TXXX" {
            // Reject opaque user-text frames rather than risk creating a duplicate private field.
            if frame[8] != 0 || frame[9] != 0 { return Err(Error::Unavailable); }
            if let Some(text) = user_text(&frame[10..])? {
                record(&mut snapshot, text)?;
                if replacement.is_some() {
                    cursor += end;
                    continue;
                }
            }
        }
        frames.extend_from_slice(frame);
        cursor += end;
    }
    let padding = old.len() - cursor;
    if let Some(text) = replacement {
        frames.extend_from_slice(&encode_user_text(text, version)?);
        // Preserve existing padding where possible; don't duplicate the audio.
        let target = frames.len().max(old.len());
        if target > MAX_HEADER { return Err(conflict()); }
        frames.resize(target, 0);
    } else {
        frames.resize(frames.len() + padding, 0);
    }
    old.clear();
    if !exists && replacement.is_none() { return Ok((snapshot, old)); }
    let mut header = vec![b'I', b'D', b'3', version, 0, 0];
    put_synchsafe(&mut header, frames.len())?;
    header.extend_from_slice(&frames);
    Ok((snapshot, header))
}

fn header(file: &mut File, kind: FileType, replacement: Option<&str>) -> Result<(Option<String>, Vec<u8>), Error> {
    match kind {
        FileType::Flac => flac_header(file, replacement),
        FileType::Mpeg => mp3_header(file, replacement),
        _ => Err(Error::Unavailable),
    }
}

pub(super) fn format(path: &Path) -> Option<FileType> {
    let writer = super::MetadataWriter::for_path(path)?;
    matches!(writer.file_type(), FileType::Flac | FileType::Mpeg).then_some(writer.file_type())
}

/// Snapshot exact private value. Invalid or duplicate fields are conflicts, not absent.
pub(super) fn snapshot(path: &Path) -> Result<Option<String>, Error> {
    let kind = format(path).ok_or(Error::Unavailable)?;
    header(&mut File::open(path).map_err(write_error)?, kind, None).map(|(text, _)| text)
}

/// Rewrite a disposable working copy, keeping each other metadata frame/block and all
/// bytes after the metadata header unchanged. Publish only after validating the new tag.
pub(super) fn edit_copy(path: &Path, text: &str, expected: Option<&str>) -> Result<(), Error> {
    if !valid_pair(text) { return Err(conflict()); }
    let kind = format(path).ok_or(Error::Unavailable)?;
    let mut original = File::open(path).map_err(write_error)?;
    let (before, updated_header) = header(&mut original, kind, Some(text))?;
    if before.as_deref() != expected { return Err(conflict()); }
    // Creating a new ID3 tag can mask an existing APE/ID3v1-only tag in the scanner.
    if kind == FileType::Mpeg && original.stream_position().map_err(write_error)? == 0 {
        let (_, raw) = super::super::lofty::read_lofty_scan(
            File::open(path).map_err(write_error)?,
            ::lofty::config::ParseOptions::new().read_cover_art(false).read_properties(false),
        ).map_err(write_error)?.ok_or(Error::Unavailable)?;
        if !raw.is_empty() { return Err(Error::Unavailable); }
        // Also refuse tag-only layouts the scanner cannot expose as text (APE footer / ID3v1).
        let len = original.metadata().map_err(write_error)?.len();
        let tail = len.min(160) as usize;
        let mut bytes = vec![0; tail];
        original.seek(SeekFrom::End(-(tail as i64))).map_err(write_error)?;
        original.read_exact(&mut bytes).map_err(write_error)?;
        if bytes.windows(8).any(|bytes| bytes == b"APETAGEX") || (tail >= 128 && &bytes[tail - 128..tail - 125] == b"TAG") {
            return Err(Error::Unavailable);
        }
        original.seek(SeekFrom::Start(0)).map_err(write_error)?;
    }
    let position = original.stream_position().map_err(write_error)?;
    let remaining = original.metadata().map_err(write_error)?.len().checked_sub(position).ok_or_else(conflict)?;
    if remaining == 0 { return Err(Error::Unavailable); }
    let mut temp = tempfile::Builder::new().prefix(WORKING_COPY_PREFIX)
        .tempfile_in(path.parent().ok_or(Error::Unavailable)?).map_err(write_error)?;
    temp.write_all(&updated_header).map_err(write_error)?;
    if io::copy(&mut original, temp.as_file_mut()).map_err(write_error)? != remaining { return Err(conflict()); }
    temp.as_file().set_permissions(original.metadata().map_err(write_error)?.permissions()).map_err(write_error)?;
    temp.as_file().sync_all().map_err(write_error)?;
    drop(original);
    if snapshot(temp.path())?.as_deref() != Some(text) { return Err(conflict()); }
    let decoded = super::read_embedded_lyrics(temp.path())?;
    let parsed = decoded.as_deref().and_then(|value| lyrics::parse_local_bilingual_ttml(lyrics::LyricsOrigin::Local, value));
    let expected_bundle = lyrics::parse_local_bilingual_ttml(lyrics::LyricsOrigin::Local, text);
    if parsed != expected_bundle { return Err(conflict()); }
    // Close all handles before replacement on Windows. The original here is only the working copy.
    let mut replacement = temp.into_temp_path();
    super::replace(&mut replacement, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use lyrics::{LyricsBundle, LyricsOrigin};

    fn pair(translation: &str) -> String {
        let original = lyrics::lyrics_from_edited_text("[00:01.000]Test")
            .unwrap().documents()[0].clone();
        let translated = lyrics::local_translation_document(&original, translation, "pt").unwrap();
        lyrics::local_bilingual_ttml(&LyricsBundle::from_documents(
            LyricsOrigin::Local, vec![original, translated],
        )).unwrap()
    }

    fn raw(path: &Path) -> super::super::RawTags {
        crate::file::lofty::read_lofty_scan(
            File::open(path).unwrap(),
            ::lofty::config::ParseOptions::new().read_cover_art(true).read_properties(false),
        ).unwrap().unwrap().1
    }

    fn flac_non_comment_blocks(bytes: &[u8]) -> Vec<(u8, Vec<u8>)> {
        let mut input = &bytes[4..];
        let mut result = Vec::new();
        loop {
            let h = take(&mut input, 4).unwrap();
            let size = u32::from_be_bytes([0, h[1], h[2], h[3]]) as usize;
            let block = take(&mut input, size).unwrap();
            if h[0] & 127 != 4 { result.push((h[0] & 127, block.to_vec())); }
            if h[0] & 128 != 0 { break; }
        }
        result
    }

    fn verify_copy(extension: &str, input: &[u8]) {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(format!("Track.{extension}"));
        fs::write(&path, input).unwrap();
        let format = format(&path).unwrap();
        let original_raw = raw(&path);
        assert!(original_raw.values().flatten().any(|value| value == "Preserve this value"));
        let mut file = File::open(&path).unwrap();
        let (before, original_header) = header(&mut file, format, None).unwrap();
        assert!(before.is_none());
        let offset = file.stream_position().unwrap() as usize;
        drop(file);
        let first = pair("[00:01.500]Teste & ç");
        edit_copy(&path, &first, None).unwrap();
        assert_eq!(snapshot(&path).unwrap().as_deref(), Some(first.as_str()));
        let mut after_raw = raw(&path);
        after_raw.remove(&KEY.to_ascii_lowercase());
        after_raw.remove(&format!("txxx:{}", KEY.to_ascii_lowercase()));
        assert_eq!(original_raw, after_raw);
        let mut file = File::open(&path).unwrap();
        let (_, updated_header) = header(&mut file, format, None).unwrap();
        let mut audio = Vec::new();
        file.read_to_end(&mut audio).unwrap();
        drop(file);
        assert_eq!(audio, input[offset..]);
        if format == FileType::Flac {
            assert_eq!(flac_non_comment_blocks(&original_header), flac_non_comment_blocks(&updated_header));
            assert!(flac_non_comment_blocks(&original_header).iter().any(|(kind, _)| *kind == 6));
        } else {
            let frames = &original_header[10..];
            let end = frames.iter().rposition(|byte| *byte != 0).unwrap() + 1;
            assert_eq!(&updated_header[10..10 + end], &frames[..end]);
            assert!(frames.windows(4).any(|bytes| bytes == b"APIC"));
        }
        let current = fs::read(&path).unwrap();
        assert!(matches!(super::super::edit_copy(
            &path, Some(extension), &super::super::TagUpdate::Lyrics("Mono edit".into()), &mut None,
        ), Err(Error::Conflict)));
        assert_eq!(fs::read(&path).unwrap(), current);
        let second = pair("[00:02.000]Outro");
        assert!(matches!(edit_copy(&path, &second, None), Err(Error::Conflict)));
        assert_eq!(fs::read(&path).unwrap(), current);
        edit_copy(&path, &second, Some(&first)).unwrap();
        assert_eq!(snapshot(&path).unwrap().as_deref(), Some(second.as_str()));
        let mut file = File::open(&path).unwrap();
        header(&mut file, format, None).unwrap();
        let mut audio_after_second = Vec::new();
        file.read_to_end(&mut audio_after_second).unwrap();
        assert_eq!(audio_after_second, audio);
    }

    #[test]
    fn freequency_local_lyrics_embedded_flac_preserves_audio_picture_and_other_tags() {
        verify_copy("flac", include_bytes!("fixtures/bilingual-silence.flac"));
    }

    #[test]
    fn freequency_local_lyrics_embedded_mp3_preserves_audio_picture_and_other_tags() {
        verify_copy("mp3", include_bytes!("fixtures/bilingual-silence.mp3"));
    }

    #[test]
    fn freequency_local_lyrics_embedded_id3v24_exact_pair_and_duplicate_conflict() {
        let text = pair("Português");
        let frame = encode_user_text(&text, 4).unwrap();
        assert_eq!(user_text(&frame[10..]).unwrap().as_deref(), Some(text.as_str()));
        let mut bytes = b"ID3\x04\x00\x00".to_vec();
        put_synchsafe(&mut bytes, frame.len() * 2).unwrap();
        bytes.extend_from_slice(&frame);
        bytes.extend_from_slice(&frame);
        assert!(matches!(mp3_header(&mut Cursor::new(bytes), None), Err(Error::Conflict)));
        let mut unsupported = Cursor::new(b"ID3\x04\x00\x80\x00\x00\x00\x00");
        assert!(matches!(mp3_header(&mut unsupported, Some(&text)), Err(Error::Unavailable)));
    }

    #[test]
    fn freequency_local_lyrics_embedded_reserved_invalid_comment_is_not_overwritten() {
        let mut block = Vec::new();
        put_le(&mut block, 0).unwrap();
        put_le(&mut block, 1).unwrap();
        let invalid = format!("{KEY}=unrelated data");
        put_le(&mut block, invalid.len()).unwrap();
        block.extend_from_slice(invalid.as_bytes());
        assert!(matches!(flac_comment(&block, Some(&pair("Teste"))), Err(Error::Conflict)));
    }
}
