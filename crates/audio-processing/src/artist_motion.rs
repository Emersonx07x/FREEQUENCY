//! Import short local artist videos into the existing animated artwork pipeline.
//! No audio sink, playback state, seek or music output is involved.
use std::io::Read;
use std::path::Path;
use std::time::{Duration, Instant};

use gst::prelude::*;
use gstreamer as gst;
use gstreamer_app::AppSink;

const INPUT_LIMIT: u64 = 128 * 1024 * 1024;
const OUTPUT_LIMIT: usize = 32 * 1024 * 1024;
const MAX_SECONDS: u64 = 15;
const MAX_EDGE: i32 = 720;
const FPS: u32 = 20;
const FRAME_MS: u32 = 1000 / FPS;
const MAX_FRAMES: usize = (MAX_SECONDS as u32 * FPS) as usize + 1;
const START_TIMEOUT: gst::ClockTime = gst::ClockTime::from_seconds(10);
const IMPORT_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Debug)]
pub enum ArtistMotionError {
    InvalidFile,
    TooLong,
    TooLarge,
    Decode,
}

// Require local MP4 or EBML video data, not a playlist or URL disguised as video.
fn check_input(path: &Path) -> Result<(), ArtistMotionError> {
    let mut file = std::fs::File::open(path).map_err(|_| ArtistMotionError::InvalidFile)?;
    let metadata = file.metadata().map_err(|_| ArtistMotionError::InvalidFile)?;
    if !metadata.is_file() {
        return Err(ArtistMotionError::InvalidFile);
    }
    if metadata.len() > INPUT_LIMIT {
        return Err(ArtistMotionError::TooLarge);
    }
    let mut header = [0; 12];
    file.read_exact(&mut header).map_err(|_| ArtistMotionError::InvalidFile)?;
    let suffix = path.extension().and_then(|ext| ext.to_str()).unwrap_or_default();
    if (suffix.eq_ignore_ascii_case("mp4") && &header[4..8] == b"ftyp")
        || (suffix.eq_ignore_ascii_case("webm") && header.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]))
    {
        Ok(())
    } else {
        Err(ArtistMotionError::InvalidFile)
    }
}

struct ImportPipeline(gst::Pipeline);

impl Drop for ImportPipeline {
    fn drop(&mut self) {
        let _ = self.0.set_state(gst::State::Null);
    }
}

/// Decode sequentially and encode opaque WebP frames. The finished animation
/// uses the same shared visibility-aware renderer as animated GIF/WebP files.
pub fn artist_motion_webp(path: &Path) -> Result<Vec<u8>, ArtistMotionError> {
    use ArtistMotionError::{Decode, TooLong};
    check_input(path)?;
    crate::ensure_gstreamer_initialized().map_err(|_| Decode)?;
    let uri = gst::glib::filename_to_uri(path, None).map_err(|_| ArtistMotionError::InvalidFile)?;
    let pipeline = ImportPipeline(
        gst::parse::launch(&format!(
            "uridecodebin3 name=decoder ! videoconvertscale \
             ! video/x-raw,format=I420,pixel-aspect-ratio=1/1,width=(int)[16,{MAX_EDGE}],height=(int)[16,{MAX_EDGE}] \
             ! videorate ! video/x-raw,framerate={FPS}/1 \
             ! webpenc quality=80 speed=2 ! appsink name=sink sync=false max-buffers=1"
        ))
        .map_err(|_| Decode)?
        .downcast::<gst::Pipeline>()
        .map_err(|_| Decode)?,
    );
    let decoder = pipeline.0.by_name("decoder").ok_or(Decode)?;
    decoder.set_property("uri", uri.as_str());
    decoder.connect("select-stream", false, |values| {
        let streams = values[1].get::<gst::StreamCollection>().ok()?;
        let stream = values[2].get::<gst::Stream>().ok()?;
        let picture = streams
            .iter()
            .find(|stream| stream.stream_type().contains(gst::StreamType::VIDEO));
        Some(i32::from(picture.as_ref() == Some(&stream)).to_value())
    });
    let sink = pipeline.0.by_name("sink").and_downcast::<AppSink>().ok_or(Decode)?;
    let bus = pipeline.0.bus().ok_or(Decode)?;
    pipeline.0.set_state(gst::State::Paused).map_err(|_| Decode)?;
    let (result, state, _) = pipeline.0.state(START_TIMEOUT);
    result.map_err(|_| Decode)?;
    if state != gst::State::Paused {
        return Err(Decode);
    }
    let duration = pipeline.0.query_duration::<gst::ClockTime>().ok_or(Decode)?;
    if duration > gst::ClockTime::from_seconds(MAX_SECONDS) {
        return Err(TooLong);
    }
    if duration == gst::ClockTime::ZERO {
        return Err(Decode);
    }
    pipeline.0.set_state(gst::State::Playing).map_err(|_| Decode)?;
    let deadline = Instant::now() + IMPORT_TIMEOUT;
    let mut animation = None;
    loop {
        if Instant::now() >= deadline {
            return Err(Decode);
        }
        if bus.timed_pop_filtered(gst::ClockTime::ZERO, &[gst::MessageType::Error]).is_some() {
            return Err(Decode);
        }
        if let Some(sample) = sink.try_pull_sample(gst::ClockTime::from_mseconds(250)) {
            let caps = sample.caps().and_then(|caps| caps.structure(0)).ok_or(Decode)?;
            let width = caps.get::<i32>("width").map_err(|_| Decode)?;
            let height = caps.get::<i32>("height").map_err(|_| Decode)?;
            if !(16..=MAX_EDGE).contains(&width) || !(16..=MAX_EDGE).contains(&height) {
                return Err(Decode);
            }
            let width = width as u32;
            let height = height as u32;
            let mux = animation.get_or_insert_with(|| WebpAnimation::new(width, height));
            if (width, height) != (mux.width, mux.height) {
                return Err(Decode);
            }
            let buffer = sample.buffer().ok_or(Decode)?;
            let bytes = buffer.map_readable().map_err(|_| Decode)?;
            mux.push(bytes.as_slice())?;
        } else if sink.is_eos() {
            break;
        }
    }
    if bus.timed_pop_filtered(gst::ClockTime::ZERO, &[gst::MessageType::Error]).is_some() {
        return Err(Decode);
    }
    animation.ok_or(Decode)?.finish()
}

// WebP RIFF animation container:
// https://developers.google.com/speed/webp/docs/riff_container
// webpenc produces one complete still WebP per frame. Retain only its
// compressed picture chunk, with a full-canvas ANMF header and no blending.
struct WebpAnimation {
    bytes: Vec<u8>,
    width: u32,
    height: u32,
    frames: usize,
}

fn u24(value: u32) -> [u8; 3] {
    let [a, b, c, _] = value.to_le_bytes();
    [a, b, c]
}

fn chunk(output: &mut Vec<u8>, tag: &[u8; 4], payload: &[u8]) {
    output.extend_from_slice(tag);
    output.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    output.extend_from_slice(payload);
    if payload.len() % 2 != 0 {
        output.push(0);
    }
}

/// Return the single opaque picture chunk including its header and padding.
fn picture_chunk(bytes: &[u8]) -> Option<&[u8]> {
    if bytes.get(..4)? != b"RIFF" || bytes.get(8..12)? != b"WEBP" {
        return None;
    }
    let size = u32::from_le_bytes(bytes.get(4..8)?.try_into().ok()?) as usize;
    if size.checked_add(8)? != bytes.len() {
        return None;
    }
    let mut offset: usize = 12;
    let mut picture = None;
    while offset < bytes.len() {
        let header = bytes.get(offset..offset.checked_add(8)?)?;
        let length = u32::from_le_bytes(header[4..8].try_into().ok()?) as usize;
        let end = offset.checked_add(8)?.checked_add(length)?.checked_add(length % 2)?;
        let encoded = bytes.get(offset..end)?;
        match &header[..4] {
            b"VP8 " | b"VP8L" if picture.is_none() && length > 0 => picture = Some(encoded),
            _ => return None,
        }
        offset = end;
    }
    picture
}

impl WebpAnimation {
    fn new(width: u32, height: u32) -> Self {
        let mut bytes = b"RIFF\0\0\0\0WEBP".to_vec();
        let mut canvas = vec![0x02, 0, 0, 0]; // animation flag
        canvas.extend_from_slice(&u24(width - 1));
        canvas.extend_from_slice(&u24(height - 1));
        chunk(&mut bytes, b"VP8X", &canvas);
        chunk(&mut bytes, b"ANIM", &[0; 6]); // transparent background, infinite loop
        Self { bytes, width, height, frames: 0 }
    }

    fn push(&mut self, encoded: &[u8]) -> Result<(), ArtistMotionError> {
        if self.frames >= MAX_FRAMES {
            return Err(ArtistMotionError::TooLong);
        }
        let picture = picture_chunk(encoded).ok_or(ArtistMotionError::Decode)?;
        if self.bytes.len().saturating_add(24).saturating_add(picture.len()) > OUTPUT_LIMIT {
            return Err(ArtistMotionError::TooLarge);
        }
        let mut frame = Vec::with_capacity(16 + picture.len());
        frame.extend_from_slice(&[0; 6]); // origin (0, 0)
        frame.extend_from_slice(&u24(self.width - 1));
        frame.extend_from_slice(&u24(self.height - 1));
        frame.extend_from_slice(&u24(FRAME_MS));
        frame.push(2); // replace canvas, keep frame until next
        frame.extend_from_slice(picture);
        chunk(&mut self.bytes, b"ANMF", &frame);
        self.frames += 1;
        Ok(())
    }

    fn finish(mut self) -> Result<Vec<u8>, ArtistMotionError> {
        if self.frames < 2 {
            return Err(ArtistMotionError::Decode);
        }
        let size = (self.bytes.len() - 8) as u32;
        self.bytes[4..8].copy_from_slice(&size.to_le_bytes());
        Ok(self.bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artist_motion_mux_rejects_invalid_frame_and_requires_two_frames() {
        // Single lossless 2x2 still WebP from a synthetic color frame.
        let encoded = b"RIFF\x1c\0\0\0WEBPVP8L\x0f\0\0\0\x2f\x01\x40\0\0\x07\x10\xfd\x8f\xfe\x07\x22\xa2\xff\x01\0";
        assert!(picture_chunk(encoded).is_some());
        let mut mux = WebpAnimation::new(2, 2);
        assert!(mux.push(b"bad input").is_err());
        mux.push(encoded).unwrap();
        assert!(mux.finish().is_err());
        let mut mux = WebpAnimation::new(2, 2);
        mux.push(encoded).unwrap();
        mux.push(encoded).unwrap();
        let output = mux.finish().unwrap();
        assert_eq!(&output[8..12], b"WEBP");
        assert_eq!(&output[30..34], b"ANIM");
        assert_eq!(output.windows(4).filter(|window| *window == b"ANMF").count(), 2);
        assert_eq!(u32::from_le_bytes(output[4..8].try_into().unwrap()) as usize, output.len() - 8);
    }
}
