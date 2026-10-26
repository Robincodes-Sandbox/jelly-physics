// The harness's audit (`node tools/game-check.mjs --audit [scenario]`): the picture a player gets, read back, to check
// that the data-side measures are measuring what is on screen. Short windows of consecutive frames (after a blast,
// in flight, a still window at the end) are photographed losslessly from the page, sampled at each world pixel's
// centre, and compared frame to frame: pixels changed, where the change is, and how well that agrees with the film
// the recorder keeps (film.mjs). Frames and a change map go to public/harness/data/audit/. Not part of a normal run.
import { mkdirSync, writeFileSync } from 'node:fs';
import * as f from './film.mjs';

// A colour step a player sees: any channel moving by more than this, of 255.
export const STEP = 24;

// The plan with the audit's pictures added: `shot` steps for every frame of each window, after the plan's own steps
// at the same tick so they never hold one back. The still window is the 12 frames before the plan's end.
export function auditPlan(sc) {
  const end = sc.plan.find((s) => s[1] === 'end')?.[0] ?? sc.plan.at(-1)[0];
  const wins = [...(sc.audit ?? []), [end - 13, 12, 'still']];
  const steps = wins.flatMap(([t, n, label]) => Array.from({ length: n }, (_, i) => [t + i, 'shot', `audit:${label}:${i}`]));
  return { plan: [...sc.plan, ...steps], windows: wins };
}

// The world rectangle [x0, y0, w, h] the audit photographs, whole pixels, and its clip on the page.
export const auditRect = `([t, w, h]) => {
  const d = globalThis.demo, [cx, cy] = d.drive.target(...[t].flat()), c = document.getElementById('view').getBoundingClientRect(), s = c.width / d.W;
  const x0 = Math.max(0, Math.round(cx - w / 2)), y0 = Math.max(0, Math.round(cy - h / 2));
  return { world: [x0, y0, w, h], s, clip: { x: c.left + x0 * s, y: c.top + (d.H - y0 - h) * s, width: w * s, height: h * s } };
}`;

// In a blank page: each PNG decoded and sampled at world-pixel centres (rows from the top), as RGB.
async function sample(page, pngs, s, w, h) {
  return page.evaluate(async ({ pngs, s, w, h }) => {
    const out = [];
    for (const b64 of pngs) {
      const bytes = Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));
      const bm = await createImageBitmap(new Blob([bytes], { type: 'image/png' }));
      const cv = new OffscreenCanvas(bm.width, bm.height), cx = cv.getContext('2d');
      cx.drawImage(bm, 0, 0);
      const img = cx.getImageData(0, 0, bm.width, bm.height).data, k = bm.width / (w * s), px = [];
      for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
        const i = (Math.floor((y + 0.5) * s * k) * bm.width + Math.floor((x + 0.5) * s * k)) * 4;
        px.push(img[i], img[i + 1], img[i + 2]);
      }
      out.push(px);
    }
    return out;
  }, { pngs, s, w, h });
}

// A change map as PNG: each world pixel coloured by how many frames of the window it changed in, over the last frame.
async function changeMap(page, last, heat, w, h, n) {
  return page.evaluate(async ({ last, heat, w, h, n }) => {
    const cv = new OffscreenCanvas(w, h), cx = cv.getContext('2d'), img = cx.createImageData(w, h);
    for (let i = 0; i < w * h; i++) {
      const a = heat[i] / Math.max(1, n), g = (last[i * 3] + last[i * 3 + 1] + last[i * 3 + 2]) / 3;
      img.data.set(heat[i] ? [194, 65 + 120 * (1 - a), 12, 255] : [g * 0.5 + 100, g * 0.5 + 100, g * 0.5 + 100, 255], i * 4);
    }
    cx.putImageData(img, 0, 0);
    const blob = await cv.convertToBlob({ type: 'image/png' });
    const buf = new Uint8Array(await blob.arrayBuffer());
    let bin = '';
    for (const b of buf) bin += String.fromCharCode(b);
    return btoa(bin);
  }, { last: Array.from(last), heat: Array.from(heat), w, h, n });
}

// The film's changed pixels per frame inside the audit's rectangle (rows from the top, as the picture), for the
// frames at the given play ticks, shifted by `lag` frames.
function filmChanges(fm, world, ticks, lag) {
  const [ax, ay, w, h] = world, [fx0, fy0, fx1, fy1] = fm.rect;
  const want = new Map(ticks.map((t, i) => [t + lag, i])), out = ticks.map(() => null);
  let prev = null;
  fm.replay((g, j) => {
    const i = want.get(fm.ticks[j]);
    if (i !== undefined && prev) {
      const set = new Set();
      for (let y = Math.max(ay, fy0); y < Math.min(ay + h, fy1); y++) for (let x = Math.max(ax, fx0); x < Math.min(ax + w, fx1); x++) {
        const q = (y - fy0) * fm.w + (x - fx0);
        if (g[q] !== prev[q]) set.add((ay + h - 1 - y) * w + (x - ax));
      }
      out[i] = set;
    }
    prev = g.slice();
  });
  return out;
}

// One scenario's audit: the photographed windows turned into numbers, written beside the frames.
export async function audit(browser, name, d, shots, rect, out, filmRegion) {
  const dir = `${out}/audit/${name}`;
  mkdirSync(dir, { recursive: true });
  const page = await browser.newPage();
  const [, , w, h] = rect.world;
  const fm = filmRegion ? f.film(d, filmRegion) : null;
  const byWin = {};
  for (const s of shots) { const [, win, i] = s.label.split(':'); (byWin[win] ??= []).push({ ...s, i: +i }); }
  const report = {};
  for (const [win, list] of Object.entries(byWin)) {
    list.sort((a, b) => a.tick - b.tick);
    const px = await sample(page, list.map((s) => s.png.toString('base64')), rect.s, w, h);
    const heat = new Uint8Array(w * h), counts = [], sets = [];
    let bb = null;
    for (let k = 1; k < px.length; k++) {
      const set = new Set();
      for (let i = 0; i < w * h; i++) {
        const dd = Math.max(Math.abs(px[k][i * 3] - px[k - 1][i * 3]), Math.abs(px[k][i * 3 + 1] - px[k - 1][i * 3 + 1]), Math.abs(px[k][i * 3 + 2] - px[k - 1][i * 3 + 2]));
        if (dd <= STEP) continue;
        set.add(i); heat[i]++;
        const x = i % w, y = (i - x) / w;
        bb = bb ? [Math.min(bb[0], x), Math.min(bb[1], y), Math.max(bb[2], x), Math.max(bb[3], y)] : [x, y, x, y];
      }
      counts.push(set.size); sets.push(set);
    }
    list.forEach((s, k) => writeFileSync(`${dir}/${win}-${String(k).padStart(2, '0')}-t${s.tick}.png`, s.png));
    writeFileSync(`${dir}/${win}-changes.png`, Buffer.from(await changeMap(page, px.at(-1), heat, w, h, px.length - 1), 'base64'));
    const r = { ticks: list.map((s) => s.tick), pixels_changed: counts, bbox_px: bb && [bb[0] + rect.world[0], rect.world[1] + h - 1 - bb[3], bb[2] - bb[0] + 1, bb[3] - bb[1] + 1] };
    if (fm) {
      // Agreement both ways, at each lag: `seen`, of the pixels the film has changing, the share that changed on screen
      // (the film counts only what a player sees); `overlap`, of the screen's changes, the share that is matter (the
      // rest is the flash, sparks, tracers and the figure, drawn over the world and not in the film).
      for (const lag of [-2, -1, 0, 1, 2]) {
        // A shot is labelled with the tick its step ran at and taken once that frame's tick has run: the film's next.
        const fc = filmChanges(fm, rect.world, list.slice(1).map((s) => s.tick + 1), lag);
        let both = 0, screen = 0, film = 0;
        sets.forEach((set, k) => { if (!fc[k]) return; screen += set.size; film += fc[k].size; for (const i of set) if (fc[k].has(i)) both++; });
        r[`lag${lag}`] = { film_changed: fc.map((s) => (s ? s.size : null)), screen_total: screen, film_total: film, overlap: screen ? both / screen : null, seen: film ? both / film : null };
      }
    }
    report[win] = r;
  }
  await page.close();
  writeFileSync(`${dir}/audit.json`, JSON.stringify(report, null, 1));
  return report;
}
