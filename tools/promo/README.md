# Promo film

`./run.sh jelly-film.mp4` records the works-page film from the local viewer (https://pixel-game-4.projects.localhost/, or set JELLY_URL), retimed on sim time to a steady 30 fps, and writes a contact sheet to sheet/. `film.mjs` is the choreography (sand, shelves, blocks, water, lava, honey, snow; then a restart, a dam and a flood); `lib.mjs` drives the viewer and records.

Known quirks: the viewer's pointer mapping uses an integer scale, so the init script fakes a 1700x1000 window; the runaway guard pauses the sim, so a 30 ms poller resumes it.

## Workshop for X

Run from the repository root on Robin's Mac with the GPU viewer served locally. JELLY_URL should end in a slash. Use the server headers for cross-origin isolation. Requires the project's Playwright Chromium with Metal, Python with NumPy, FFmpeg with libx264 and Caddy for the optional local preview.

```sh
JELLY_URL=http://127.0.0.1:8796/ node tools/promo/workshop-x.mjs
node tools/promo/workshop-cut.mjs
sh tools/promo/workshop-preview.sh
```

[Watch and download](http://127.0.0.1:8797/) or [review the filmstrip](http://127.0.0.1:8797/frames.html). The MP4 stays local in tools/promo/jelly-physics-x.mp4. The preview serves just the export and its review files. Stop it before rebuilding.

The nine scenes use real simulation ticks. Pass a take name to recapture just that scene. Shots use normal speed or half speed, with straight cuts and a title over the final wave. The stereo track is synthesised locally. The master runs 750 frames at 30 fps, 1920 by 1080, H.264 with AAC.
