# Omni Utility — HyperFrames Video Sources

Deterministic HTML + CSS + GSAP video compositions rendered frame-by-frame with **HyperFrames** (`heygen-com/hyperframes`, Apache 2.0) and **FFmpeg**.

## Compositions
- [`launch-film/index.html`](launch-film/index.html) — 18s Apple-keynote-style commercial (`1280×720`, 30 fps) exported to `../site/assets/omni-launch-film.mp4` + `omni-launch-poster.jpg`.
- [`feature-demo/index.html`](feature-demo/index.html) — 22s 4-chapter interactive demo (`0:00` CLI & QR, `0:05.5` GAP v2.2.0 & Cedar, `0:11` System-1 & 20 AI Providers, `0:16.5` NixOS Flake & Doctor) exported to `../site/assets/omni-feature-demo.mp4` + `omni-demo-poster.jpg`.

## Local Preview & Re-render
```bash
npx -y hyperframes@latest browser ensure
npx -y hyperframes@latest check video/launch-film --json
npx -y hyperframes@latest preview video/launch-film
npx -y hyperframes@latest render video/launch-film --output video/launch-film/renders/raw.mp4 --fps 30

ffmpeg -y -i video/launch-film/renders/raw.mp4 \
  -c:v libx264 -profile:v high -level 4.1 -pix_fmt yuv420p -crf 22 -preset slow -movflags +faststart -an \
  site/assets/omni-launch-film.mp4
```

To add background music for social uploads, drop a licensed MP3 into `assets/music.mp3` and mount `<audio id="bgm" src="assets/music.mp3" data-start="0" data-duration="18" data-volume="0.8">` inside the composition root.
