Synthetic Artist Motion test clips (no third-party images/music). The two
one-second patterned clips contain a generated tone to exercise video-only
stream selection; the 16-second black clip checks the duration limit.
Generated using FFmpeg for test fixtures only (not a player dependency):

```sh
ffmpeg -f lavfi -i testsrc2=size=160x90:rate=30:duration=1 -f lavfi -i sine=frequency=440:sample_rate=48000:duration=1 -c:v libx264 -pix_fmt yuv420p -preset ultrafast -crf 30 -c:a aac -b:a 48k -movflags +faststart -shortest artist-motion.mp4
ffmpeg -f lavfi -i testsrc2=size=160x90:rate=30:duration=1 -f lavfi -i sine=frequency=440:sample_rate=48000:duration=1 -c:v libvpx -pix_fmt yuv420p -b:v 100k -c:a libopus -b:a 32k -shortest artist-motion.webm
ffmpeg -f lavfi -i color=c=black:size=32x32:rate=1:duration=16 -c:v libvpx -b:v 30k -an artist-motion-too-long.webm
```
