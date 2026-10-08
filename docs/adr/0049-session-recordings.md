# 0049 Session recordings: a replayable log, a note, a list of what is open

Status: accepted, 2026-10-08.

## Context

Robin, 2026-10-07: a way to record a session in the viewer with start and stop, then say what is wrong (typed or a
voice note), saved with enough to recreate and test it, timestamped, and marked off once fixed. Not tons of data.

## Decision

**Log the inputs, not the state.** The GPU path is deterministic per device (ADR 0011), so the calls the viewer makes
into the `GpuView` from a scene's start are the run. `public/viewer/record.js` wraps the view in a proxy that logs
each `frame`, `paint`, `erase`, `warm`, `body`, `temperature_view`, `resize` and `reset`:

- A frame's arguments only when they change, and only while pouring or pushing (otherwise the pointer is not read by
  `Live::tick`, so they are zeroed for the view too). The tick count per frame is one base-36 character.
- Pointer positions are rounded to 1/16 canvas pixel before the view sees them, so what is logged is what ran.
- A body's mask as run lengths.
- Every 2 s: a sample (frame, tick, particles, vmax, substeps, fps) and a **print**: `GpuView::request_print` copies
  the particles after that frame's ticks, `take_print` returns "tick count hash" once it lands, the hash a wrapping
  sum of FNV-1a over each particle's bits (the GPU's appends do not fix slot order). One more at the stop.
- An hour of frames or 200k events at most; past it the log stops and says so (`full`).

The log runs from every scene start; it is in memory until a recording is saved. **rec** in the header marks the
stretch: stills (640 px webp) at its start, every 5 s, and at its stop, 12 at most. On stop a panel asks what is
wrong: a textarea, and a voice clip (opus at 32 kb/s, 3 minutes at most).

**Saved outside `public/`.** `public/notes/save.php` (local network only, 6 MB cap, fixed file names) writes
`recordings/<UTC time>/`: `meta.json`, `note.txt`, `log.json.gz`, `voice.webm`, `still-<frame>-t<tick>.webp`,
`status.json`. `recordings/` is not in git. A minute of pouring with heat is about 15 kB without the voice.

**Replay.** `?replay=<id>[&speed=n]` loads the log, starts the recorded scene and start on the GPU path, and feeds the
calls to the bare view at the recorded surface size, n x 2 ticks an animation frame, to the stop. After each frame a
print was asked at, it asks too; `jpReplay.done` holds both. `tools/notes.mjs`:

- `list`, `show <id>`: open ones first; meta, note, transcript, samples, prints, stills.
- `transcribe <id>`: the voice by local Whisper (`mlx_whisper`, large-v3-turbo, already cached), ElevenLabs as a
  fallback (the key on this machine lacks `speech_to_text`).
- `replay <id> [--speed n] [--shots dir]`: the replay in headless Chromium on Metal; each print recorded against
  replayed into `replay.json`; non-zero when any differs.
- `done <id> <commit> [how]`, `reopen <id>`: `status.json`.

On the same build and device every print must match; that checks the recording. After a fix they differ by design,
and the replay's shots and samples are what show it fixed. A fix that matters gets a case in `data/cases/` from the
recording's numbers (ADR 0018), so it stays fixed.

## Limits

- **Bodies** are not exact: their push comes back from the GPU when it lands (`Coupling::tick`), not at a fixed tick,
  so a replay with bodies follows the same inputs but may drift. Their prints say so when it happens.
- The CPU path has no log (it has `save`, ADR 0031): a recording there keeps stills and the note.
- Another device or a changed build replays the same inputs to a different run.
- POTENTIAL: a native `jp replay <id>` feeding the log to `Live::headless`, so a recording becomes a measured case
  without a browser.

## CPU backport

Nothing in the simulation. The CPU path would log `jp_fill`, `jp_body`, `jp_grab` and the pour per tick the same way;
its replay is exact everywhere, bodies included.
