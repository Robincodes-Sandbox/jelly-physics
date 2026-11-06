// The material editor end to end (pixel-game-4#229), read from the sim, on the CPU path with the sun and the backdrop
// off. Through the editor's window: water's viscosity and sand's friction angle changed (and a friction angle of 95
// refused), applied; then a reload, a switch to the built-in water and back, an export, a reset of everything, the
// import of the export, and the diffs between them.
// The effect is measured in sims of the check's own, built by the page's wasm over the table the viewers are built
// over (jpDebug.cpu), stepped tick by tick and read from the engine's frame, where air is the background colour:
//   repose: sand poured slowly, 2 cells wide at a row a tick (the viewer's ROWS_PER_S) from 60 cells up, for 10 s, then left until the heap's
//           profile stops changing; the angle of its flanks between a fifth and four fifths of its height, fitted by
//           least squares, both sides averaged. (A column let fall measures the run-out, not the repose: at 15 degrees
//           it ran from wall to wall.)
//   spread: a block of water 40 x 60 cells let go on the floor; how fast its footprint widens over the first 0.4 s.
// A sim is deterministic, so the switch back to the built-in water must give the first numbers exactly. Last, the
// GPU path's own baked table, where there is one.
// node tools/materials-check.mjs [url]
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const base = process.argv[2] ?? 'https://pixel-game-4.projects.localhost/';
const url = `${base}${base.includes('?') ? '&' : '?'}gpu=0&light=0&backdrop=0`;
const BUILTIN = readFileSync(new URL('../data/materials.toml', import.meta.url), 'utf8');
// Steeper, not shallower: below about 25 degrees the granular model does not hold the angle (poured, 22 gave 16, 20
// gave 8, 15 gave 2 and still flowing; 30 to 45 come out within 4 degrees of it), so a shallower one would measure that.
const VISC_PA_S = 1000, FRICTION_DEG = 45, BAD_FRICTION_DEG = 95;

const browser = await chromium.launch({ channel: 'chromium', args: ['--ignore-certificate-errors'] });
const page = await browser.newPage({ viewport: { width: 1920, height: 1080 }, ignoreHTTPSErrors: true });
const errors = [];
page.on('pageerror', (e) => errors.push(e.message));
const fails = [];
const expect = (ok, what) => { if (!ok) fails.push(what); return ok; };
const ready = async () => {
  await page.waitForFunction(() => globalThis.jpDebug?.cpu().h !== undefined && !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
  await page.waitForTimeout(300);
};

// Runs in the page: both measures in sims of their own over the table in use.
const measure = () => page.evaluate(() => {
  const { jp, h } = globalThis.jpDebug.cpu();
  const AIR = [20, 21, 24], WALL = 4, TICK_S = 1 / 60;
  const name = (s, id) => { const p = jp.jp_material_name(s, id); return new TextDecoder().decode(new Uint8Array(jp.memory.buffer, p, jp.jp_name_len(s, id)).slice()); };
  function sim() {
    const s = jp.jp_create(jp.jp_scene(h), jp.jp_pixel_size(h));
    jp.jp_light(s, 0);
    jp.jp_step(s);
    const ids = {};
    for (let id = 1; id <= jp.jp_material_count(s); id++) ids[name(s, id)] = id;
    return { s, ids, w: jp.jp_width(s), ht: jp.jp_height(s), x0: jp.jp_view_x0(s), y0: jp.jp_view_y0(s), m: jp.jp_pixel_size(s) };
  }
  // Each interior column's height of matter above the floor, in cells.
  function profile({ s, w, ht }) {
    const p = jp.jp_render(s);
    const f = new Uint8Array(jp.memory.buffer, p, w * ht * 4).slice();
    const out = [];
    for (let x = WALL; x < w - WALL; x++) {
      let top = 0;
      for (let row = 0; row < ht - WALL; row++) {
        const i = (row * w + x) * 4;
        if (f[i] !== AIR[0] || f[i + 1] !== AIR[1] || f[i + 2] !== AIR[2]) { top = ht - WALL - row; break; }
      }
      out.push(top);
    }
    return out;
  }
  const fit = (pts) => {
    const n = pts.length, sx = pts.reduce((a, [x]) => a + x, 0), sy = pts.reduce((a, [, y]) => a + y, 0);
    const sxx = pts.reduce((a, [x]) => a + x * x, 0), sxy = pts.reduce((a, [x, y]) => a + x * y, 0);
    return (n * sxy - sx * sy) / (n * sxx - sx * sx);
  };
  // Repose.
  const a = sim();
  const mid = a.x0 + (a.w >> 1), floor = a.y0 + WALL;
  const POUR_TICKS = 600, POUR_W = 2, POUR_ROWS_S = 60, POUR_UP = 60;
  for (let i = 0; i < POUR_TICKS; i++) { jp.jp_pour(a.s, a.ids.sand, mid - POUR_W / 2, floor + POUR_UP, POUR_W, POUR_ROWS_S); jp.jp_step(a.s); }
  let prev = '', still = 0, ticks = POUR_TICKS;
  const SETTLE_CHECK = 30, MAX_TICKS = POUR_TICKS + 900;
  while (ticks < MAX_TICKS && still < 2) {
    for (let i = 0; i < SETTLE_CHECK; i++) jp.jp_step(a.s);
    ticks += SETTLE_CHECK;
    const now = profile(a).join(',');
    still = now === prev ? still + 1 : 0;
    prev = now;
  }
  const hs = profile(a);
  const top = Math.max(...hs), peak = hs.indexOf(top);
  const flank = (lo, hi) => hs.map((y, x) => [x, y]).slice(lo, hi).filter(([, y]) => y > 0.2 * top && y < 0.8 * top);
  const left = flank(0, peak + 1), right = flank(peak, hs.length);
  const deg = (pts) => (pts.length >= 2 ? Math.atan(Math.abs(fit(pts))) * 180 / Math.PI : NaN);
  const repose = { deg: (deg(left) + deg(right)) / 2, left: deg(left), right: deg(right), top, base: hs.filter((y) => y > 0).length, ticks, settled: still >= 2 };
  jp.jp_forget(a.s);
  // Spread.
  const b = sim();
  const bmid = b.x0 + (b.w >> 1), bfloor = b.y0 + WALL;
  jp.jp_fill(b.s, b.ids.water, bmid - 20, bfloor, bmid + 20, bfloor + 60);
  jp.jp_step(b.s);
  const width = () => profile(b).filter((y) => y > 0).length;
  const w0 = width();
  const SPREAD_TICKS = 24;
  for (let i = 0; i < SPREAD_TICKS; i++) jp.jp_step(b.s);
  const w1 = width();
  const spread = { w0, w1, m_s: ((w1 - w0) * b.m) / (SPREAD_TICKS * TICK_S) };
  jp.jp_forget(b.s);
  return { repose, spread };
});
const fmt = (r) => `repose ${r.repose.deg.toFixed(1)} deg (left ${r.repose.left.toFixed(1)}, right ${r.repose.right.toFixed(1)}, top ${r.repose.top}, base ${r.repose.base} cells, ${r.repose.ticks} ticks${r.repose.settled ? '' : ', NOT settled'})  spread ${r.spread.m_s.toFixed(2)} m/s (${r.spread.w0} -> ${r.spread.w1} cells in 0.4 s)`;
const stored = () => page.evaluate(() => JSON.parse(localStorage.getItem('jp-materials-v1') ?? 'null'));
const field = (key) => page.locator(`.ed-f[data-field=${key}]`);
async function set(material, key, value) {
  await page.locator(`.ed-row[data-name="${material}"] .ed-name`).click();
  const input = field(key).locator('input[type=text]');
  await input.fill(String(value));
  await input.dispatchEvent('change');
}
async function apply() {
  await page.locator('#ed-apply').click();
  await ready();
}

await page.goto(url);
await ready();
await page.evaluate(() => localStorage.removeItem('jp-materials-v1'));
await page.reload();
await ready();
const lines = [];
const before = await measure();
lines.push(`built-in        ${fmt(before)}`);

// The editor, from water's edit control in the palette.
await page.locator('#palette button', { hasText: /^water$/ }).hover();
await page.locator('#palette button', { hasText: /^water$/ }).locator('.ed').click();
expect(await page.locator('#ed-win').isVisible(), 'the edit control did not open the editor');
expect(await page.locator('.ed-row').count() >= 38, `the editor lists ${await page.locator('.ed-row').count()} materials`);
await set('water', 'viscosity_pa_s', VISC_PA_S);
await set('sand', 'friction_angle_deg', BAD_FRICTION_DEG);
const why = (await field('friction_angle_deg').locator('.why').textContent()).trim();
expect(why && !(await stored()).rows.sand, `a friction angle of ${BAD_FRICTION_DEG} was kept (${why || 'no reason shown'})`);
lines.push(`refused         friction_angle_deg = ${BAD_FRICTION_DEG}: ${why}`);
await set('sand', 'friction_angle_deg', FRICTION_DEG);
const saved = await stored();
expect(saved?.rows?.water?.values?.viscosity_pa_s === VISC_PA_S && saved?.rows?.sand?.values?.friction_angle_deg === FRICTION_DEG, `stored ${JSON.stringify(saved)}`);
expect((await page.locator('#ed-state').textContent()).includes('not applied'), 'the editor does not say the changes wait on apply');
await apply();
const after = await measure();
lines.push(`custom          ${fmt(after)}`);
expect(after.repose.deg > before.repose.deg + 4, `sand's heap did not steepen: ${before.repose.deg.toFixed(1)} -> ${after.repose.deg.toFixed(1)} deg`);
expect(after.spread.m_s < before.spread.m_s * 0.7, `water did not spread slower: ${before.spread.m_s.toFixed(2)} -> ${after.spread.m_s.toFixed(2)} m/s`);
expect(await page.locator('#palette button.custom').count() >= 2, 'the palette does not mark the custom materials');

// A reload keeps them, and builds over them from the start.
await page.reload();
await ready();
expect(JSON.stringify(await stored()) === JSON.stringify(saved), 'the stored materials changed over a reload');
const reloaded = await measure();
lines.push(`after reload    ${fmt(reloaded)}`);
expect(JSON.stringify(reloaded) === JSON.stringify(after), 'after a reload the sims differ from the applied ones');
await page.locator('#mat-all').click();
await page.locator('.ed-row[data-name="water"] .ed-name').click();
expect(await field('viscosity_pa_s').locator('input[type=text]').inputValue() === String(VISC_PA_S), 'the editor does not show the stored viscosity after a reload');

// Water switched to the built-in row and back: its values kept, the sims exactly the built-in and the custom ones.
await page.locator('.ed-row[data-name="water"] .tog').click();
await apply();
const off = await measure();
lines.push(`water default   ${fmt(off)}`);
expect(off.spread.m_s === before.spread.m_s && off.spread.w1 === before.spread.w1, 'with water switched off the spread is not the built-in one');
expect(JSON.stringify(off.repose) === JSON.stringify(after.repose), 'switching water off changed the sand');
expect((await stored()).rows.water?.values?.viscosity_pa_s === VISC_PA_S, 'switching water off lost its values');
await page.locator('.ed-row[data-name="water"] .tog').click();
await apply();
const on = await measure();
expect(JSON.stringify(on) === JSON.stringify(after), 'switching water back on did not give the custom sims');
lines.push(`water custom    ${on.spread.m_s === after.spread.m_s ? 'same as custom' : 'DIFFERS'}`);

// Export, reset, import, diff.
const exportAs = async (scope, whole) => {
  await page.locator('#ed-scope').selectOption(scope);
  await page.locator('#ed-whole').selectOption(whole ? '1' : '0');
  await page.locator('#ed-export').click();
  return page.locator('#ed-text').inputValue();
};
const diffRows = await exportAs('custom', false);
const wholeAll = await exportAs('all', true);
const wantDiff = `[[material]]\nname = "water"\nviscosity_pa_s = ${VISC_PA_S.toFixed(1)}\n\n[[material]]\nname = "sand"\nfriction_angle_deg = ${FRICTION_DEG.toFixed(1)}\n`;
expect(diffRows === wantDiff, `the custom rows exported as\n${diffRows}`);
const changedLines = wholeAll.split('\n').filter((l, i) => l !== BUILTIN.split('\n')[i]);
lines.push(`export          custom rows ${diffRows.split('\n').length - 1} lines; every row whole, ${wholeAll.length} bytes, lines unlike data/materials.toml: ${changedLines.length}`);
await page.locator('#ed-reset-all').click();
await page.locator('#ask-yes').click();
expect(Object.keys((await stored()).rows).length === 0, 'reset all left rows');
expect(await exportAs('all', true) === BUILTIN, 'with nothing custom, every row whole is not data/materials.toml');
for (const [label, text] of [['custom rows', diffRows], ['every row whole', wholeAll]]) {
  await page.locator('#ed-reset-all').click();
  await page.locator('#ask-yes').click();
  await page.locator('#ed-text').fill(text);
  await page.locator('#ed-import').click();
  const got = await stored();
  const same = JSON.stringify(got.rows) === JSON.stringify(saved.rows);
  expect(same, `import of ${label} stored ${JSON.stringify(got.rows)}`);
  const again = await exportAs('custom', false);
  expect(again === diffRows, `the import of ${label} exports differently`);
  lines.push(`import          ${label}: ${same ? 'same rows' : 'DIFFERENT rows'}, re-export ${again === diffRows ? 'identical' : 'DIFFERS'}`);
}
const bad = '[[material]]\nname = "water"\nviscosity_pa_s = -3\n';
await page.locator('#ed-text').fill(bad);
await page.locator('#ed-import').click();
const msg = await page.locator('#ed-msg').textContent();
expect(msg.startsWith('import refused') && JSON.stringify((await stored()).rows) === JSON.stringify(saved.rows), `a bad import: ${msg}`);
lines.push(`bad import      ${msg}`);
await page.evaluate(() => localStorage.removeItem('jp-materials-v1'));

// The GPU path bakes the table too: the hose's exit speed there is sqrt(2 p / rho) of the material's density
// (crates/gpu/src/live/pour.rs), so water and oil at twice their density leave at 1/sqrt(2) the speed. Skipped
// without WebGPU.
const gpage = await browser.newPage({ viewport: { width: 1280, height: 800 }, ignoreHTTPSErrors: true });
gpage.on('pageerror', (e) => errors.push(e.message));
const HOSE_PA = 2000, NOZZLE_PX = 2;
const speeds = () => gpage.evaluate(([pa, px]) => {
  const v = globalThis.jpDebug.view();
  const { jp, h } = globalThis.jpDebug.cpu();
  const out = {};
  for (let id = 1; id <= jp.jp_material_count(h); id++) {
    const p = jp.jp_material_name(h, id);
    const n = new TextDecoder().decode(new Uint8Array(jp.memory.buffer, p, jp.jp_name_len()).slice());
    if (n === 'water' || n === 'oil') out[n] = v.hose_speed(pa, id, px);
  }
  return out;
}, [HOSE_PA, NOZZLE_PX]);
const gpuReady = () => gpage.waitForFunction(() => globalThis.jpDebug?.view?.() || /cpu|wasm/.test(document.getElementById('status').textContent), null, { timeout: 40000 }).then(() => gpage.evaluate(() => !!globalThis.jpDebug.view()));
await gpage.goto(base);
if (await gpuReady()) {
  const g0 = await speeds();
  await gpage.evaluate(() => localStorage.setItem('jp-materials-v1', JSON.stringify({ version: 1, rows: { water: { on: true, values: { density_kg_m3: 2000 } }, oil: { on: true, values: { density_kg_m3: 1660 } } } })));
  await gpage.reload();
  await gpuReady();
  const g1 = await speeds();
  await gpage.evaluate(() => localStorage.removeItem('jp-materials-v1'));
  const r = (k) => g1[k] / g0[k];
  for (const k of ['water', 'oil']) expect(Math.abs(r(k) - Math.SQRT1_2) < 1e-3, `GPU hose speed of ${k} at twice the density: ratio ${r(k)}`);
  lines.push(`gpu hose        water ${g0.water.toFixed(3)} -> ${g1.water.toFixed(3)} m/s, oil ${g0.oil.toFixed(3)} -> ${g1.oil.toFixed(3)} m/s at twice the density (ratios ${r('water').toFixed(4)}, ${r('oil').toFixed(4)}; 1/sqrt 2 is 0.7071)`);
} else {
  lines.push('gpu hose        skipped: no GPU path here');
}
fails.push(...errors.map((e) => `pageerror ${e}`));
console.log(`${lines.join('\n')}\n${fails.length ? `FAIL\n  ${fails.join('\n  ')}` : 'ok'}`);
await browser.close();
process.exit(fails.length ? 1 : 0);
