// Characters 2 in the viewer (pixel-game-4#300, docs/plans/figure2.md, ADR 0117), checked from series the page records
// each frame (jpCharacters' rows and jpFigure2's world readout against the engine's tick), not from pictures. At x1,
// x2.5 and x10 (b = k/10, ADR 0110), on the beach start (sand to the left, water to the right) and the puddle:
// - the feet on the sand: their height against the sand's either side, standing and walking;
// - the sand under a walk: what the grains were given against what the ground gave the box (mass exact), and the
//   grains displaced along the walk against a strip of the same sand nobody walked on;
// - water: the push the matter gave a figure wading through a puddle, and the water parted round its legs;
// - a pistol round: the knock against the change in the figure's speed over its tick (m dv = J plus what the ground
//   gave it that tick and its weight), the shooter's recoil the same way;
// - a falling block: the knock it gave the figure it landed on, against J/m;
// - lying down by a wall: the lean the fall stopped at (or the fall turned back off a wall it came flush on), and
//   the head kept out of the wall;
// - a save while one lies down and a load after it has got up: the cast back where and as it was.
// Stills go to ~/Movies/jelly-figure2/. Non-zero on any miss.
// node tools/figure2-check.mjs [base url] [scales, comma separated]
import { createRequire } from 'node:module';
import { mkdirSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const base = process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/figure2/';
const SCALES = (process.argv[3] ?? '1,2.5,10').split(',').map(Number);
const STILLS = `${homedir()}/Movies/jelly-figure2`;
const TICK_S = 1 / 60;
const G = 9.81;
// The sandbox's walls and inside (public/viewer/starts.js), start px; the box's width in world px is d times BOX_W.
const WALL = 4;
const BOX_W = 408;
// The beach (starts.js): sand to SAND_TOP from the left wall to SAND_END, water to the right.
const SAND_TOP = 70;
const SAND_END = 160;
// `?figure=1` puts Figure 1 down a share across the box (characters.js START_AT): it stands and walks on the beach's
// sand from there. The sand nobody walks on is from CONTROL_AT start px for STRIP_PX; the walk's strip is as long. The
// struck figure stands WALL_GAP_SHARE of a height from the left wall.
const CONTROL_AT = 4;
const STRIP_PX = 52;
const WALL_GAP_SHARE = 0.4;
const SHOOTER_GAP_PX = 18;
// How long the walks are held, s.
const WALK_S = 1.5;
// Bands. The feet on the sand: the most they sit below the sand either side, px (the sand's own roughness is a pixel).
const DIP_PX = 1;
// What the grains take against the loose share of what the box was given: a share (float sums over a walk).
const REACTION_BAND = 0.01;
// The change of speed a knock makes against J/m, a share: the same tick's ground stop and drive take a little.
const KNOCK_BAND = 0.1;
// The struck figure's lean against the wall stops short of lying flat by at least this, rad.
const WALL_LEAN_RAD = 0.1;

const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, deviceScaleFactor: 3, ignoreHTTPSErrors: true });
const errors = [];
page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
page.on('pageerror', (e) => errors.push(`pageerror ${e.message}`));
const wait = (ms) => page.waitForTimeout(ms);
const results = [];
const record = {};
let ok = true;
let tag = '';
const check = (name, pass, got) => { results.push(`${pass ? 'ok  ' : 'MISS'}  ${tag}${name}${got === undefined ? '' : `  (${JSON.stringify(got)})`}`); if (!pass) ok = false; };
const round = (v, n = 3) => +Number(v).toFixed(n);
const mean = (a) => a.reduce((s, v) => s + v, 0) / Math.max(1, a.length);
const hold = async (key, ms) => { await page.keyboard.down(key); await wait(ms); await page.keyboard.up(key); };

// The page records every frame: the engine's tick, each figure's row and its world readout.
async function recorder() {
  await page.evaluate(() => {
    globalThis.fig2 = [];
    const loop = () => {
      const v = jpDebug.view();
      if (v) globalThis.fig2.push({ tick: v.ticks(), rows: jpCharacters.rows().map((r) => ({ ...r, w: jpFigure2.world(r.id) })) });
      if (globalThis.fig2.length < 30000) requestAnimationFrame(loop);
    };
    requestAnimationFrame(loop);
  });
}
const mark = () => page.evaluate(() => globalThis.fig2.length);
async function series(id, from = 0) {
  const s = await page.evaluate(([id, from]) => globalThis.fig2.slice(from).map((f) => ({ tick: f.tick, r: f.rows.find((r) => r.id === id) })).filter((f) => f.r), [id, from]);
  return s.map((f) => ({ t: f.tick * TICK_S, ...f.r }));
}
const now = async (id) => (await series(id, (await mark()) - 1)).at(-1);
// The particle copy's grains, liquid or any, in a world px rectangle: [x, y] each.
async function particles(x0, y0, x1, y1, family) {
  return page.evaluate(([x0, y0, x1, y1, family]) => {
    const v = jpDebug.view();
    const fam = new Map(JSON.parse(v.materials()).map((m) => [m.id, m.family]));
    const c = v.copy();
    const out = [];
    for (let i = 0; i + 4 < c.length; i += 5) {
      const [x, y, , , m] = [c[i], c[i + 1], c[i + 2], c[i + 3], c[i + 4]];
      if (x >= x0 && x < x1 && y >= y0 && y < y1 && (!family || fam.get(m) === family)) out.push([x, y]);
    }
    return out;
  }, [x0, y0, x1, y1, family]);
}
// How many of the grains first seen in a rectangle are not within half a pixel of where any grain is now: those moved.
function moved(before, after) {
  const at = new Set(after.map(([x, y]) => `${Math.floor(x)},${Math.floor(y)}`));
  return before.filter(([x, y]) => !at.has(`${Math.floor(x)},${Math.floor(y)}`)).length;
}

let canvas, frame;
const toPage = (x, y) => [canvas.x + (x - frame[0]) * canvas.width / frame[2], canvas.y + (frame[3] - (y - frame[1])) * canvas.height / frame[3]];
async function still(name, x, y, half = 20) {
  const [px, py] = toPage(x, y + half / 3);
  const k = canvas.width / frame[2];
  await page.screenshot({ path: `${STILLS}/${name}.png`, clip: { x: px - half * k, y: py - half * k * 0.6, width: 2 * half * k, height: 1.2 * half * k } });
}
// Opens a start with Figure 1 on it (the page senses the matter for figures only once it has one); Figure 1's id.
async function open(start, scale) {
  await page.goto(`${base}?start=${encodeURIComponent(start)}&scale=${scale}&figure=1`);
  await page.waitForSelector('.pane canvas:not(.over)', { timeout: 15000 });
  await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
  // The materials list (pixel-game-4#205) is two thirds of the window tall and lies over the box's lower left, where
  // the knock by the wall is clicked: folded, the clicks reach the canvas.
  await page.evaluate(() => { if (!document.getElementById('mat-win')?.classList.contains('folded')) document.getElementById('mat-fold')?.click(); });
  canvas = await page.locator('.pane canvas:not(.over)').boundingBox();
  frame = await page.evaluate(() => jpCharacters.frame());
  await page.waitForFunction(() => jpCharacters.rows().length > 0, null, { timeout: 15000 });
  await recorder();
  return page.evaluate(() => jpCharacters.rows()[0].id);
}
// A figure on the first ground below the top of the box at start px column x; its id. The engine's copy of the matter
// lands a few frames after the page starts, and a figure needs it to stand, so the first may take a few tries.
async function spawn(x, d, facing, take) {
  for (let i = 0; i < 50; i++) {
    const id = await page.evaluate(([x, y, facing, take]) => jpCharacters.spawn(x, y, facing, take), [frame[0] + (WALL + x) * d, frame[1] + frame[3] * 0.95, facing, take]);
    if (id >= 0) return id;
    await wait(100);
  }
  return -1;
}
// Fires the driven figure's gun at world point (x, y) once.
async function fireAt(x, y) {
  const [px, py] = toPage(x, y);
  await page.mouse.move(px, py);
  await wait(500);
  await page.mouse.down(); await wait(60); await page.mouse.up();
}

async function beach(k) {
  const b = k / 10;
  const a = await open('beach', k);
  const d = frame[2] / BOX_W;
  const x0 = frame[0];
  const wallX = x0 + WALL * d;
  const top = frame[1] + (WALL + SAND_TOP) * d;
  const r = (record[k] = {});

  // Standing on the sand.
  check('a figure stands on the beach\'s sand', a >= 0, a);
  await wait(1500);
  let from = await mark();
  await wait(1000);
  let s = await series(a, from);
  const kg = s[0]?.kg ?? NaN;
  const dip = (f) => f.w.surroundPx - f.feet[1];
  const standDip = s.filter((f) => f.state === 'stand' && Number.isFinite(f.w.surroundPx)).map(dip);
  // What the ground gave the box over a tick standing, against its weight's.
  const weight = s.filter((f) => f.state === 'stand').map((f) => f.w.contactY / (kg * G * TICK_S));
  // What the sand under the feet is owed, against what it took: the loose share of the ground's contact, less the
  // matter's push the ground bore, each push by the loose share of the pose it was measured on (bedX, bedY): a push
  // read back after the feet left the sand still goes back to it (docs/plans/figure2.md, the jump from sand).
  const share = (fs) => {
    const given = fs.reduce((t, f) => t + Math.hypot(f.w.contactX * f.w.loose - f.w.bedX, f.w.contactY * f.w.loose - f.w.bedY), 0);
    const took = fs.reduce((t, f) => t + Math.hypot(f.w.reactionX, f.w.reactionY), 0);
    return given > 0 ? took / given : NaN;
  };
  r.stand = { kg: round(kg, 4), dip_px: [round(Math.min(...standDip), 2), round(Math.max(...standDip), 2)], feet_px: round(s.at(-1)?.feet[1] - top, 2),
    weight_share: round(mean(weight)), loose: round(mean(s.map((f) => f.w.loose))), layer_kg: round(mean(s.map((f) => f.w.layerKg)), 4), reaction_share: round(share(s)) };
  check('standing, its feet are on the sand, not in it', standDip.length > 10 && Math.max(...standDip) <= DIP_PX, r.stand);
  check('the ground gives it its weight each tick', Math.abs(r.stand.weight_share - 1) < 0.02, r.stand);
  check('and the sand under it takes that back, mass exact', r.stand.loose > 0.9 && Math.abs(r.stand.reaction_share - 1) < REACTION_BAND, r.stand);
  await still(`x${k}-1-standing`, s.at(-1).feet[0], s.at(-1).feet[1]);

  // The walk over the sand, and a strip of the same sand nobody walks on.
  const fx = s.at(-1).feet[0];
  const strip = [fx - 4 * d, top - 4 * d, fx + (STRIP_PX - 4) * d, top + 2 * d];
  const control = [x0 + (WALL + CONTROL_AT) * d, top - 4 * d, x0 + (WALL + CONTROL_AT + STRIP_PX) * d, top + 2 * d];
  const pathBefore = await particles(...strip, 'granular');
  const controlBefore = await particles(...control, 'granular');
  from = await mark();
  await hold('d', WALK_S * 1000);
  await wait(600);
  const pathAfter = await particles(...strip, 'granular');
  const controlAfter = await particles(...control, 'granular');
  s = await series(a, from);
  const walking = s.filter((f) => f.state === 'walk' && Number.isFinite(f.w.surroundPx));
  const walkDip = walking.map(dip);
  const walked = (s.at(-1).feet[0] - s[0].feet[0]);
  r.walk = {
    walked_px: round(walked, 1), dip_px: [round(Math.min(...walkDip), 2), round(Math.max(...walkDip), 2)], dip_mean_px: round(mean(walkDip), 2),
    grounded: round(walking.filter((f) => f.grounded).length / Math.max(1, walking.length)), reaction_share: round(share(s)),
    drive_ns: round(s.reduce((t, f) => t + f.w.contactX, 0), 4), sand_given_ns: round(s.reduce((t, f) => t + f.w.reactionX, 0), 4),
    moved: moved(pathBefore, pathAfter), of: pathBefore.length, control_moved: moved(controlBefore, controlAfter), control_of: controlBefore.length,
  };
  check('walking, its feet stay on the sand, not in it', walking.length > 10 && r.walk.dip_mean_px <= DIP_PX / 2 && r.walk.dip_px[1] <= DIP_PX + 0.5 && r.walk.grounded > 0.9, r.walk);
  check('the sand takes back what the walk was given, mass exact', Math.abs(r.walk.reaction_share - 1) < REACTION_BAND && r.walk.sand_given_ns < 0, r.walk);
  check('and the walk moves the sand it went over, more than the same sand left alone', walked > 10 && r.walk.moved > 2 * r.walk.control_moved + 2, r.walk);
  await still(`x${k}-2-walked`, s.at(-1).feet[0] - 10 * d, s.at(-1).feet[1], 24);

  // A pistol round, and the wall: the struck figure stands near the left wall, a shooter to its right.
  const struckAt = (WALL_GAP_SHARE * (s.at(-1).heightPx)) / d;
  const struck = await spawn(struckAt, d, 1, false);
  let target = null;
  for (let i = 0; i < 30 && target?.state !== 'stand'; i++) { await wait(100); target = await now(struck); }
  const shooter = await spawn(struckAt + SHOOTER_GAP_PX, d, -1, true);
  check('a shooter and a figure by the wall', struck >= 0 && shooter >= 0 && target?.state === 'stand', { struck, shooter, state: target?.state });
  await wait(800);
  const health0 = (await now(struck))?.w.health;
  from = await mark();
  await fireAt(target.feet[0], target.feet[1] + target.heightPx * 0.6);
  let down = null;
  for (let i = 0; i < 30 && !down; i++) { await wait(100); const f = await now(struck); if (f?.state === 'down') down = f; }
  await wait(200);
  const ks = await series(struck, from - 1);
  const ss = await series(shooter, from - 1);
  // The first knock after the click, read in the first frame that shows it alone (the count up by one).
  const first = (fs) => fs.find((f) => f.w.hits === fs[0].w.hits + 1) ?? fs.at(-1);
  const hit = first(ks);
  const recoil = first(ss);
  // The knock's share of the change in speed across, and the tick's balance: mass times that change is the knock
  // plus what the ground and the matter gave the box the same tick (its grip, a slope that turns it, a wall it was
  // thrown at) and its weight over the tick; the miss is what that leaves, as a share of the knock.
  const knockOf = (f) => {
    const miss = Math.hypot(f.kg * f.w.hitDvX - f.w.hitRestX - f.w.hitX, f.kg * f.w.hitDvY - f.w.hitRestY + f.kg * G * TICK_S - f.w.hitY);
    return { j_ns: [round(f.w.hitX, 4), round(f.w.hitY, 4)], dv_m_s: [round(f.w.hitDvX), round(f.w.hitDvY)], want_m_s: round(f.w.hitX / f.kg),
      share: round(f.w.hitDvX / (f.w.hitX / f.kg)), along: round((f.w.hitDvX * f.w.hitX + f.w.hitDvY * f.w.hitY) / Math.hypot(f.w.hitX, f.w.hitY)),
      rest_ns: [round(f.w.hitRestX, 4), round(f.w.hitRestY, 4)], miss: round(miss / Math.hypot(f.w.hitX, f.w.hitY), 4) };
  };
  r.knock = { ...knockOf(hit), hits: hit.w.hits, health_before: round(health0), health: round(ks.at(-1).w.health), hit_m_s: round(ks.at(-1).w.hitMS), knock_max_m_s: round(12 * Math.sqrt(b)) };
  r.recoil = { ...knockOf(recoil), recoil_ns: [round(recoil.w.recoilX, 4), round(recoil.w.recoilY, 4)], states: [...new Set(ss.map((f) => f.state))] };
  check('the round knocks the figure: m dv is J with what the ground gave it that tick', hit.w.hits > ks[0].w.hits && hit.w.hitX < 0 && r.knock.along > 0
    && r.knock.miss < KNOCK_BAND, r.knock);
  check('a hit past hurt costs it health', health0 === 1 && r.knock.health < 1 && r.knock.health >= 0, r.knock);
  check('the shooter takes the recoil back along the aim: J, with what held it that tick, is m dv', recoil.w.recoilX > 0 && recoil.w.hitX > 0 && recoil.w.hits > ss[0].w.hits
    && r.recoil.along > 0 && r.recoil.miss < KNOCK_BAND, r.recoil);
  // Lying by the wall: the lean the fall stopped at, and the head's reach toward it, px past the wall's face.
  // The lean toward the wall (on its left: -theta), and the head's reach past its face. Thrown flush on it, the fall
  // turns back off it: lying flat away is the other way it can respect the wall.
  const lean = down ? -down.theta : NaN;
  const head = down ? down.feet[0] - down.heightPx * Math.max(0, Math.sin(lean)) : NaN;
  r.wall = { gap_px: round(target.feet[0] - wallX, 1), height_px: target.heightPx, lean_rad: round(lean), head_past_wall_px: round(wallX - head, 2) };
  const leans = lean > 0 && lean < Math.PI / 2 - WALL_LEAN_RAD;
  const fellBack = Math.abs(lean + Math.PI / 2) < WALL_LEAN_RAD;
  check('knocked toward the wall it falls against it, or back off it, not through it', !!down && (leans || fellBack) && wallX - head <= 1, r.wall);
  if (down) await still(`x${k}-3-down-by-the-wall`, down.feet[0], down.feet[1]);

  // A save while one lies there alive (struck or shooter: the world's pistol can kill the one and floor the other),
  // a load after it has got up.
  // The save and the rows it is held against are read in the same frame, as are the load and the rows after it.
  const { saved, rows0 } = await page.evaluate(() => ({ saved: [...jpFigure2.save()], rows0: jpCharacters.rows().map((f) => ({ ...f, w: jpFigure2.world(f.id) })) }));
  const lying = rows0.find((f) => f.state === 'down' && f.w.health > 0 && (f.id === struck || f.id === shooter))
    ?? rows0.find((f) => f.state === 'down' && f.w.health > 0);
  let up = false;
  for (let i = 0; i < 120 && !up && lying; i++) { await wait(100); up = (await now(lying.id))?.state === 'stand'; }
  const { ids, rows1 } = await page.evaluate((b) => ({ ids: jpFigure2.load(new Uint8Array(b)), rows1: jpCharacters.rows().map((f) => ({ ...f, w: jpFigure2.world(f.id) })) }), saved);
  const same = rows0.map((f0, i) => {
    const f1 = rows1[i];
    return f1 && { state: [f0.state, f1.state], feet_px: round(Math.hypot(f1.feet[0] - f0.feet[0], f1.feet[1] - f0.feet[1]), 3), theta: round(f1.theta - f0.theta, 4), falls: [f0.falls, f1.falls], health: [round(f0.w.health), round(f1.w.health)] };
  });
  r.save = { bytes: saved.length, figures: rows0.length, ids: ids.length, lying: lying?.id ?? null, got_up_first: up, same };
  check('a save while it lies down, loaded after it got up, puts every figure back where and as it was', up && ids.length === rows0.length && rows1.length === rows0.length
    && same.every((x) => x && x.state[0] === x.state[1] && x.feet_px < 0.01 && Math.abs(x.theta) < 1e-3 && x.falls[0] === x.falls[1] && x.health[0] === x.health[1]), r.save);
  const back = ids[rows0.findIndex((f) => f.id === lying?.id)];
  let again = false;
  for (let i = 0; i < 120 && !again; i++) { await wait(100); again = (await now(back))?.state === 'stand'; }
  check('and the loaded figure gets up again', again, { back });
  const bytes = await page.evaluate(() => jpFigure2.load(new Uint8Array([1, 0, 0, 0, 9])).length);
  check('bytes that do not read change nothing', bytes === 0 && (await page.evaluate(() => jpCharacters.rows().length)) === rows0.length, bytes);
  // K and L from the keyboard: K keeps, the figure driven (the load hands the first to the player) walks away, L
  // brings it back.
  const driven = ids[0];
  let k0 = await now(driven);
  for (let i = 0; i < 40 && !(k0?.state === 'stand' && Math.hypot(...k0.v) < 0.05); i++) { await wait(100); k0 = await now(driven); }
  from = await mark();
  await page.keyboard.press('k');
  await hold('d', 500);
  await wait(300);
  await page.keyboard.press('l');
  await wait(100);
  const rows2 = await page.evaluate(() => jpCharacters.rows());
  const k1 = rows2[0];
  const away = (await series(driven, from)).at(-1);
  const kl = { state: k0?.state, health: k0 && round(k0.w.health), kept: k0 && round(k0.feet[0], 2), walked: away && round(away.feet[0], 2), back: k1 && round(k1.feet[0], 2) };
  check('K keeps the figures and L puts them back', rows2.length === rows0.length && !!k1 && Math.abs(k1.feet[0] - k0.feet[0]) < 0.5 && Math.abs(away.feet[0] - k0.feet[0]) > 2, kl);
}

async function falling(k) {
  // A wood block dropped on a figure standing on the beach's sand.
  const a = await open('beach', k);
  const r = record[k];
  await wait(1500);
  const f0 = await now(a);
  const w = Math.max(2, Math.round(f0.heightPx * 0.5));
  const dropPx = Math.round(f0.heightPx * 1.5);
  const from = await mark();
  const placed = await page.evaluate(([x, y, w]) => {
    const v = jpDebug.view();
    const wood = JSON.parse(v.materials()).find((m) => m.name === 'wood').id;
    return v.body(wood, Math.round(x - w / 2), Math.round(y), w, w, new Uint8Array(w * w).fill(1));
  }, [f0.feet[0], f0.feet[1] + f0.heightPx + dropPx, w]);
  await wait(1500);
  const s = await series(a, from);
  const hit = s.find((f) => f.w.bodiesY < 0);
  const last = s.findLast((f) => f.w.hits > 0);
  r.block = hit
    ? { side_px: w, drop_px: dropPx, bodies_ns: round(hit.w.bodiesY, 4), j_ns: round(last.w.hitY, 4), dv_m_s: round(last.w.hitDvY), want_m_s: round(last.w.hitY / last.kg), states: s.map((f) => f.state).filter((st, i, l) => st !== l[i - 1]), health: round(s.at(-1).w.health) }
    : { side_px: w, drop_px: dropPx, placed };
  // The ground stops the knock's downward share in the same tick, so the falling block is read by what it gave.
  check('a block dropped on a figure knocks it down onto its feet: the push it gave', placed && !!hit && hit.w.bodiesY < 0, r.block);
  await still(`x${k}-4-block`, f0.feet[0], f0.feet[1]);
}

async function puddle(k) {
  // Wading: the puddle is WALL px of water on the box's floor.
  const a = await open('puddle', k);
  const d = frame[2] / BOX_W;
  const r = record[k];
  await wait(1500);
  const from = await mark();
  const walk = hold('d', WALK_S * 1000);
  await wait(WALK_S * 600);
  const f = await now(a);
  const half = 1.5;
  const legs = await particles(f.feet[0] - half, f.feet[1], f.feet[0] + half, f.feet[1] + f.heightPx * 0.3, 'liquid');
  const away = await particles(f.feet[0] + 40 * d - half, f.feet[1], f.feet[0] + 40 * d + half, f.feet[1] + f.heightPx * 0.3, 'liquid');
  await walk;
  const s = (await series(a, from)).filter((x) => x.state === 'walk');
  r.wade = { push_ns: round(mean(s.map((x) => x.w.pushX)), 5), held_ns: round(mean(s.map((x) => x.w.heldX)), 5), legs: legs.length, away: away.length, speed_m_s: round(mean(s.map((x) => x.v[0]))) };
  check('wading, the water pushes back on the legs', s.length > 10 && r.wade.push_ns < 0 && r.wade.held_ns < 0, r.wade);
  check('and parts round them', r.wade.away > 0 && r.wade.legs < r.wade.away, r.wade);
  await still(`x${k}-5-wading`, f.feet[0], f.feet[1]);
}

try {
  mkdirSync(STILLS, { recursive: true });
  for (const k of SCALES) {
    tag = `x${k}  `;
    await beach(k);
    await falling(k);
    await puddle(k);
  }
  tag = '';
  check('no page errors', errors.length === 0, errors.slice(0, 3));
} catch (e) {
  check(`ran to the end: ${e.message}`, false);
} finally {
  await browser.close();
}
writeFileSync(`${STILLS}/series.json`, JSON.stringify(record, null, 1));
console.log(results.join('\n'));
console.log(JSON.stringify(record));
console.log(ok ? 'figure2-check: all ok' : 'figure2-check: MISSED');
process.exit(ok ? 0 : 1);
