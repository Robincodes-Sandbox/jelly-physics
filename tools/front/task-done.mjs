// Is each scene's task doable on the real controls, how long does it take, and does it finish by itself?
// The scene is opened by its picture; the material is the one the page then puts in hand. Four times a second the world
// is read off the engine: material per cell, blobs, cubes. The series go to <folder>/<kind>-<scene>-<alone|done>.json.
// node tools/front/task-done.mjs <folder> <phone|side|desktop> <alone|done> <scene,scene> [seconds each] [url]. GPU, bounded.
import { createRequire } from 'node:module';
import { mkdirSync, writeFileSync } from 'node:fs';
const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const [out, kind, how, list, secs = '14', url = 'https://pixel-game-4.projects.localhost/b/sandbox-front/'] = process.argv.slice(2);
mkdirSync(out, { recursive: true });
const size = { phone: { width: 390, height: 844 }, side: { width: 844, height: 390 }, desktop: { width: 1440, height: 900 } }[kind];
// Where a person would hold: fractions of the toy, from the top left. One point is held; several are swept back and forth.
const PATH = {
  '@rotors': [[0.27, 0.2]], '@spillway': [[0.5, 0.25]], '@mill': [[0.5, 0.2]], '@chamber': [[0.35, 0.2], [0.65, 0.2]],
  '@pegs': [[0.1, 0.12], [0.9, 0.12]], '@lagoon': [[0.12, 0.2]], '@levels': [[0.15, 0.3]], '@platforms': [[0.1, 0.12], [0.9, 0.12]],
  '@landscape': [[0.06, 0.2]],
};
const browser = await chromium.launch({ channel: 'chromium', args: ['--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal', '--ignore-certificate-errors'] });
const stop = setTimeout(() => { console.log('stopped at 115 s'); browser.close(); }, 115000);
try {
  const page = await (await browser.newContext({ viewport: size, ignoreHTTPSErrors: true, reducedMotion: 'reduce' })).newPage();
  page.on('pageerror', (e) => console.log('page error', e.message));
  await page.goto(url);
  await page.waitForFunction(() => globalThis.jpFront?.state().empty > 0, null, { timeout: 30000 });
  await page.evaluate(() => {
    globalThis.readWorld = () => {
      const v = jpDebug.view(), [w, h] = [v.world_width?.() ?? 0, v.world_height?.() ?? 0];
      v.sense();
      const occ = v.occupancy(), W = jpDone.w, H = occ.length / W, S = 3, cells = [];
      for (let y = 1; y < H; y += S) { let row = ''; for (let x = 1; x < W; x += S) row += String.fromCharCode(48 + v.material_at(x, y)); cells.push(row); }
      const blobs = [];
      for (let id = 0, left = v.entity_count(); left && id < 5000; id++) { const e = v.entity_pose_v1(id); if (e.length) { left--; blobs.push([+e[0].toFixed(1), +e[1].toFixed(1), +e[4].toFixed(1)]); } }
      return { t: Math.round(performance.now()), W, H, cells, blobs, cubes: [...v.gelatin_state()].map((n) => +n.toFixed(1)),
        bodies: v.body_trace().split('\n').filter((l) => l.startsWith('body ')).map((l) => { const id = +l.split(' ')[1]; return [id, ...[...v.body_pose(id)].map((n) => +n.toFixed(2))]; }) };
    };
    const [w, h] = jpFront.state().world; globalThis.jpDone = { w, h };
  });
  console.log('canvas', JSON.stringify(await page.evaluate(() => ({ ...jpDone, occ: jpDebug.view().occupancy().length }))));
  for (const scene of list.split(',')) {
    try {
      const link = page.locator(`#more a[data-scene="${scene}"]`);
      await link.scrollIntoViewIfNeeded(); await link.click({ timeout: 4000 });
      await page.waitForTimeout(700);
      const b = await page.locator('.pane canvas').first().boundingBox();
      const at = ([x, y]) => [b.x + b.width * x, b.y + b.height * y];
      const series = [await page.evaluate(() => readWorld())], name = `${out}/${kind}-${scene.slice(1)}-${how}`;
      await page.screenshot({ path: `${name}-0.png` });
      const path = PATH[scene], t0 = Date.now(), end = t0 + secs * 1000;
      if (how === 'done') { await page.mouse.move(...at(path[0])); await page.mouse.down(); }
      for (let i = 1; Date.now() < end; i++) {
        if (how === 'done' && path.length > 1) {
          const k = (Date.now() - t0) / 1500 % 2, u = k > 1 ? 2 - k : k;
          await page.mouse.move(...at([path[0][0] + (path[1][0] - path[0][0]) * u, path[0][1]]));
        }
        await page.waitForTimeout(path.length > 1 ? 60 : 200);
        if (path.length === 1 || i % 4 === 0) series.push(await page.evaluate(() => readWorld()));
        if (i === 12) await page.screenshot({ path: `${name}-1.png` });
      }
      if (how === 'done') await page.mouse.up();
      await page.waitForTimeout(400); await page.screenshot({ path: `${name}-2.png` });
      series.push(await page.evaluate(() => readWorld()));
      writeFileSync(`${name}.json`, JSON.stringify({ names: await page.evaluate(() => Object.fromEntries(JSON.parse(jpDebug.view().materials()).map((m) => [m.id, m.name]))), series }));
      console.log(scene, how, series.length, 'reads', await page.evaluate(() => JSON.stringify({ task: document.querySelector('#task').textContent, hand: document.querySelector('#front [data-pick][aria-pressed=true]')?.dataset.pick })));
    } catch (e) { console.log(scene, 'slip', e.message.split('\n')[0]); }
  }
} finally { clearTimeout(stop); await browser.close(); }
