// Frame by frame (Robin, 2026-10-10: "analyse frame by frame, 5 to 10 frames in a row"). The picture after every
// tick is kept, the last few seconds' worth. Space pauses and resumes. Paused, `.` steps one tick on, or forward
// through the kept frames while looking back, and `,` steps back through them. F lays out the ROW frames ending at
// the one shown, zoomed together: the wheel zooms every frame at the same spot, a drag pans them all, D shows each
// frame's change from the one before it, S saves the row as a PNG, F or Escape closes it. GPU path only.

import { download } from './tools.js';
import * as backdrop from './backdrop.js';

const ROW = 10;
// Kept frames are full canvas copies: at most KEEP of them and at most KEEP_BYTES between them.
const KEEP = 30, KEEP_BYTES = 320e6;
// D: a pixel whose colour moved by more than DIFF_MIN (0 to 255 a channel, summed) is drawn white over a dimmed frame.
const DIFF_MIN = 24, DIM = 0.25;
const LABEL_PX = 14;

let kept = [], pool = [], back = 0, want = 0, live = null, shade = null, film = null;
const pauseBtn = document.getElementById('pause');

{
  addEventListener('keydown', (e) => {
    if (document.body.classList.contains('front')) return;
    if (e.target.closest?.('select, input, textarea') || e.metaKey || e.ctrlKey || e.altKey) return;
    if (film) { filmKey(e); return; }
    if (e.key === ' ') { e.preventDefault(); pauseBtn.click(); }
    else if (e.key === '.') { pauseNow(); if (back > 0) show(back - 1); else want++; }
    else if (e.key === ',') { pauseNow(); show(Math.min(back + 1, kept.length - 1)); }
    else if (e.key === 'f' && kept.length) { pauseNow(); openFilm(); }
    else return;
    e.preventDefault();
  });
  pauseBtn.addEventListener('click', () => { if (!paused()) show(0); });
}

const paused = () => pauseBtn.getAttribute('aria-pressed') === 'true';
function pauseNow() { if (!paused()) pauseBtn.click(); }

// One tick asked for by `.`, taken by the frame loop while paused.
export function step() {
  if (want <= 0) return false;
  want--;
  return true;
}

// After a frame's picture, in the same task so the canvas still holds it; kept only when the world moved.
export function keep(canvas, ticks, tick, t) {
  live = canvas;
  if (ticks <= 0 || !canvas.width) return;
  const most = Math.max(ROW, Math.min(KEEP, Math.floor(KEEP_BYTES / (canvas.width * canvas.height * 4))));
  while (kept.length >= most) pool.push(kept.shift().c);
  let c = pool.pop();
  if (!c || c.width !== canvas.width || c.height !== canvas.height) {
    c = document.createElement('canvas');
    c.width = canvas.width; c.height = canvas.height;
  }
  const g = c.getContext('2d');
  // Over a backdrop the air is clear (backdrop.js); a kept frame gets the old air under it, as it was drawn before.
  if (backdrop.on()) { g.fillStyle = backdrop.AIR; g.fillRect(0, 0, c.width, c.height); }
  g.drawImage(canvas, 0, 0);
  kept.push({ c, tick, t });
  if (back > 0) show(0);
}

// The kept frame `n` back from the newest over the live canvas; 0 takes the cover away.
function show(n) {
  back = Math.max(0, n);
  if (back === 0 || !live) { shade?.remove(); shade = null; return; }
  const f = kept[kept.length - 1 - back];
  if (!shade) {
    shade = document.createElement('canvas');
    live.after(shade);
  }
  shade.width = f.c.width; shade.height = f.c.height;
  shade.className = 'over';
  shade.style.width = `${live.clientWidth}px`; shade.style.height = `${live.clientHeight}px`;
  const g = shade.getContext('2d');
  g.drawImage(f.c, 0, 0);
  label(g, `${back} back  tick ${f.tick}  t ${f.t.toFixed(3)} s`, shade.width / live.clientWidth);
}

function label(g, text, scale) {
  g.font = `${LABEL_PX * scale}px ui-monospace, monospace`;
  const w = g.measureText(text).width;
  g.fillStyle = 'rgba(0,0,0,0.7)';
  g.fillRect(0, 0, w + 8 * scale, (LABEL_PX + 6) * scale);
  g.fillStyle = '#e6e7ea';
  g.fillText(text, 4 * scale, (LABEL_PX + 1) * scale);
}

// The row: frames, a shared view (centre and source pixels a panel pixel) and whether to show change.
function openFilm() {
  const end = kept.length - back;
  const frames = kept.slice(Math.max(0, end - ROW), end);
  const div = document.createElement('div');
  div.style.cssText = 'position:fixed;inset:0;background:#111316;z-index:50;display:grid;gap:4px;padding:4px;grid-template-columns:repeat(5,1fr);align-content:start;font:12px ui-monospace,monospace;color:#e6e7ea';
  const panelW = Math.floor((innerWidth - 8 - 4 * 4) / 5);
  const src = frames[0].c;
  const panelH = Math.min(Math.round(panelW * src.height / src.width), Math.floor((innerHeight - 40) / 2));
  const panels = frames.map((f) => {
    const p = document.createElement('canvas');
    p.width = panelW; p.height = panelH;
    p.style.cssText = 'cursor:crosshair;display:block';
    div.append(p);
    return p;
  });
  const help = document.createElement('div');
  help.style.cssText = 'grid-column:1/-1;padding:2px 4px';
  help.textContent = `ticks ${frames[0].tick} to ${frames[frames.length - 1].tick}  wheel zooms, drag pans, D change, S save, F or Esc closes`;
  div.append(help);
  document.body.append(div);
  film = { div, frames, panels, cx: src.width / 2, cy: src.height / 2, z: Math.max(src.width / panelW, src.height / panelH), diff: false };
  let drag = null;
  div.onwheel = (e) => {
    const p = panels.indexOf(e.target);
    if (p < 0) return;
    e.preventDefault();
    const [x, y] = at(e);
    const k = Math.exp(Math.sign(e.deltaY) * 0.15);
    film.z = Math.min(film.z0 ?? (film.z0 = film.z), Math.max(0.05, film.z * k));
    film.cx = x - (e.offsetX - panelW / 2) * film.z;
    film.cy = y - (e.offsetY - panelH / 2) * film.z;
    drawFilm();
  };
  div.onpointerdown = (e) => { if (panels.includes(e.target)) drag = [e.clientX, e.clientY]; };
  div.onpointermove = (e) => {
    if (!drag) return;
    film.cx -= (e.clientX - drag[0]) * film.z; film.cy -= (e.clientY - drag[1]) * film.z;
    drag = [e.clientX, e.clientY];
    drawFilm();
  };
  div.onpointerup = () => { drag = null; };
  drawFilm();
}

// Source pixel under the pointer.
function at(e) {
  return [film.cx + (e.offsetX - film.panels[0].width / 2) * film.z, film.cy + (e.offsetY - film.panels[0].height / 2) * film.z];
}

function drawFilm() {
  const { frames, panels, cx, cy, z, diff } = film;
  const [w, h] = [panels[0].width, panels[0].height];
  const [sx, sy, sw, sh] = [cx - w / 2 * z, cy - h / 2 * z, w * z, h * z];
  let prev = null;
  frames.forEach((f, i) => {
    const g = panels[i].getContext('2d');
    g.imageSmoothingEnabled = false;
    g.fillStyle = '#000'; g.fillRect(0, 0, w, h);
    g.drawImage(f.c, sx, sy, sw, sh, 0, 0, w, h);
    const now = g.getImageData(0, 0, w, h);
    if (diff && prev) {
      const out = g.createImageData(w, h);
      let moved = 0;
      for (let k = 0; k < now.data.length; k += 4) {
        const d = Math.abs(now.data[k] - prev.data[k]) + Math.abs(now.data[k + 1] - prev.data[k + 1]) + Math.abs(now.data[k + 2] - prev.data[k + 2]);
        const on = d > DIFF_MIN;
        moved += on;
        for (let c = 0; c < 3; c++) out.data[k + c] = on ? 255 : now.data[k + c] * DIM;
        out.data[k + 3] = 255;
      }
      g.putImageData(out, 0, 0);
      label(g, `tick ${f.tick}  ${(100 * moved / (w * h)).toFixed(1)} % changed`, 1);
    } else {
      label(g, `tick ${f.tick}  t ${f.t.toFixed(3)} s`, 1);
    }
    prev = now;
  });
}

function filmKey(e) {
  e.preventDefault();
  if (e.key === 'Escape' || e.key === 'f') { film.div.remove(); film = null; }
  else if (e.key === 'd') { film.diff = !film.diff; drawFilm(); }
  else if (e.key === 's') {
    const [w, h] = [film.panels[0].width, film.panels[0].height];
    const out = document.createElement('canvas');
    out.width = w * 5; out.height = h * Math.ceil(film.panels.length / 5);
    film.panels.forEach((p, i) => out.getContext('2d').drawImage(p, (i % 5) * w, Math.floor(i / 5) * h));
    const f = film.frames;
    out.toBlob((b) => download(b, `jp-frames-${f[0].tick}-${f[f.length - 1].tick}${film.diff ? '-change' : ''}.png`));
  }
}

// For headless checks: frames kept, the one shown, and the open row's ticks.
globalThis.jpFrames = { kept: () => kept.length, newest: () => kept.at(-1)?.tick, back: () => back, row: () => film?.frames.map((f) => f.tick) ?? null };
