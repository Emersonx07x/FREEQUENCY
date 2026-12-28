# Synthetic preservation fixtures

Both files contain 0.12 seconds of digitally generated mono silence at 44.1 kHz,
ordinary title/artist/lyrics/unknown text tags and a two-pixel-square synthetic
PNG cover. Generated locally with FFmpeg `anullsrc` and a solid-color PNG; no
recorded music or third-party artwork is included. The MP3 uses ID3v2.3.
The Rust regression tests copy these fixtures to temporary directories and verify
audio byte preservation, existing tags/picture, a new bilingual payload, stale
snapshot conflicts and safe rejection of a legacy mono write. A separate unit
test covers ID3v2.4 frame encoding and duplicate detection.
