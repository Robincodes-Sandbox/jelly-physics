// The rec button and the note (ADR 0049). The log runs from the scene's start; rec marks the stretch Robin means,
// takes small stills through it, and on stop asks what is wrong, typed or spoken. Save posts the lot to
// notes/save.php, which keeps it outside public/ in recordings/<id>/.
import { Log, wrap, sample } from './record.js';
import * as backdrop from './backdrop.js';

const STILL_W = 640, STILL_EVERY_S = 5, MAX_STILLS = 12, SAMPLE_EVERY_S = 2, VOICE_MAX_S = 180;
const $ = (id) => document.getElementById(id);

let log = null, canvas = null, on = null, pending = null, stills = [], lastStill = 0, lastSample = 0, info = {};

// A fresh log for a scene just started; returns the view to use in its place. With no view (the CPU path) there is
// no log, and a recording keeps stills and the note only.
export function begin(view, cv, meta) {
  // A restart while recording ends the recording with the stretch it has.
  if (on) { on.to = log?.frame ?? 0; finish(); }
  canvas = cv;
  info = meta;
  log = view ? new Log(meta) : null;
  pending = null;
  lastSample = 0;
  return view ? wrap(view, log) : view;
}

// After each frame's picture, in the same task so the canvas still holds it.
export function after(view, fps) {
  const now = performance.now() / 1000;
  if (log && view) {
    poll(view);
    if (now - lastSample >= SAMPLE_EVERY_S) { sample(log, view, fps); ask(view); lastSample = now; }
  }
  if (!on) return;
  if (on.want === 'last') { still(view); on.want = 'land'; }
  if (on.want === 'land') {
    // The stop's own print, asked once the last is in, and waited for, a couple of seconds at most.
    if (!log || !view) finish();
    else if (on.asked === undefined) {
      if (pending === null) { sample(log, view, fps); ask(view); on.asked = pending; on.to = log.frame; }
    } else if (pending === null || ++on.waited > 120) finish();
  } else if (on.want === 'first' || (stills.length < MAX_STILLS - 1 && now - lastStill >= STILL_EVERY_S)) {
    still(view);
    lastStill = now;
    on.want = null;
  }
}

// A print of the particles at a frame (GpuView::request_print), so a replay can be checked against it.
function ask(view) { if (pending === null && view.request_print()) pending = log.frame; }
function poll(view) {
  if (pending === null) return;
  const s = view.take_print();
  if (s) { log.prints.push([pending, s]); pending = null; }
}

function still(view) {
  const c = document.createElement('canvas');
  c.width = STILL_W;
  c.height = Math.round(STILL_W * canvas.height / canvas.width);
  const g = c.getContext('2d');
  // The backdrop as it stood under the clear air (backdrop.js), so the still is what was on screen.
  backdrop.under(g, c.width, c.height);
  g.drawImage(canvas, 0, 0, c.width, c.height);
  const frame = log?.frame ?? stills.length;
  const tick = view ? view.ticks() : 0;
  const p = new Promise((ok) => c.toBlob(ok, 'image/webp', 0.8)).then((b) => ({ frame, tick, blob: b }));
  stills.push(p);
}

export function recording() { return !!on; }

export function toggle() {
  if (on) stop();
  else {
    stills = [];
    on = { from: log?.frame ?? 0, at: new Date().toISOString(), want: 'first' };
    lastStill = 0;
    $('rec').classList.add('live');
    $('rec').textContent = 'stop';
  }
}

function stop() {
  if (!on) return;
  on.to = log?.frame ?? 0;
  on.want = 'last';
  on.waited = 0;
}

function finish() {
  const r = on;
  on = null;
  $('rec').classList.remove('live');
  $('rec').textContent = 'rec';
  const meta = { ...info, from: r.from, to: r.to, at: r.at, frames: log?.frame ?? 0, log_full: log?.full ?? false };
  panel({ ...r, log: log ? JSON.stringify({ ...log.toJSON(), meta }) : null, stills: stills.slice(), meta });
}

// The note: what is wrong, typed, and a voice clip if wanted.
function panel(r) {
  const p = $('note');
  p.hidden = false;
  $('note-text').value = '';
  $('note-state').textContent = `frames ${r.from} to ${r.to}, ${r.stills.length} stills${r.log ? '' : ', no log (cpu path)'}`;
  let voice = null, rec = null, timer = 0;
  $('note-voice').textContent = 'voice';
  $('note-voice').onclick = async () => {
    if (rec) { rec.stop(); return; }
    let stream;
    try { stream = await navigator.mediaDevices.getUserMedia({ audio: true }); } catch (e) { $('note-state').textContent = `no microphone: ${e.message}`; return; }
    const parts = [];
    rec = new MediaRecorder(stream, { mimeType: 'audio/webm;codecs=opus', audioBitsPerSecond: 32000 });
    rec.ondataavailable = (e) => parts.push(e.data);
    rec.onstop = () => {
      stream.getTracks().forEach((t) => t.stop());
      clearTimeout(timer);
      voice = new Blob(parts, { type: 'audio/webm' });
      rec = null;
      $('note-voice').textContent = `voice ${(voice.size / 1024).toFixed(0)} kB, again`;
    };
    rec.start();
    timer = setTimeout(() => rec?.stop(), VOICE_MAX_S * 1000);
    $('note-voice').textContent = 'stop voice';
  };
  $('note-cancel').onclick = () => { rec?.stop(); p.hidden = true; };
  $('note-save').onclick = async () => {
    if (rec) { rec.stop(); await new Promise((ok) => setTimeout(ok, 200)); }
    $('note-state').textContent = 'saving';
    const f = new FormData();
    const build = await fetch('viewer/build.txt', { cache: 'no-store' }).then((x) => (x.ok ? x.text() : '')).catch(() => '');
    f.append('meta', JSON.stringify({ ...r.meta, build: build.trim() }));
    f.append('note', $('note-text').value);
    if (r.log) f.append('log', await gzip(r.log), 'log.json.gz');
    if (voice) f.append('voice', voice, 'voice.webm');
    for (const s of await Promise.all(r.stills)) if (s.blob) f.append('stills[]', s.blob, `still-${String(s.frame).padStart(6, '0')}-t${s.tick}.webp`);
    const res = await fetch('notes/save.php', { method: 'POST', body: f }).then((x) => x.json()).catch((e) => ({ error: e.message }));
    if (res.error) { $('note-state').textContent = `not saved: ${res.error}`; return; }
    $('note-state').textContent = `saved ${res.id}, ${(res.bytes / 1024).toFixed(0)} kB`;
    setTimeout(() => { p.hidden = true; }, 1500);
  };
}

async function gzip(text) {
  const s = new Blob([text]).stream().pipeThrough(new CompressionStream('gzip'));
  return new Response(s).blob();
}

// A saved recording's log, for `?replay=<id>`.
export async function load(id) {
  const r = await fetch(`notes/get.php?id=${encodeURIComponent(id)}&f=log`);
  if (!r.ok) throw new Error(`no log for ${id} (${r.status})`);
  const text = await new Response(r.body.pipeThrough(new DecompressionStream('gzip'))).text();
  return JSON.parse(text);
}
