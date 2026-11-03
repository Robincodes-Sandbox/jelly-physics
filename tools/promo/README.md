# Promo film

`./run.sh jelly-film.mp4` records the works-page film from the local viewer (https://pixel-game-4.projects.localhost/, or set JELLY_URL), retimed on sim time to a steady 30 fps, and writes a contact sheet to sheet/. `film.mjs` is the choreography (sand, shelves, blocks, water, lava, honey, snow; then a restart, a dam and a flood); `lib.mjs` drives the viewer and records.

Known quirks: the viewer's pointer mapping uses an integer scale, so the init script fakes a 1700x1000 window; the runaway guard pauses the sim, so a 30 ms poller resumes it.
