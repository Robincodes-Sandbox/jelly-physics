// Round six: recorded bubble state for every mover and two review stills.
// node tools/guns-r6.mjs <branch-url> <output-dir>
import { createRequire } from 'node:module';
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');
const [url, dir] = process.argv.slice(2);
if (!url || !dir) throw new Error('usage: guns-r6.mjs <url> <output-dir>');
mkdirSync(dir, { recursive: true });
const browser = await chromium.launch({ channel: 'chromium', args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'] });
const recorded = [];
try {
  for (const kind of ['sand-wall', 'rifle', 'pistol', 'shotgun', 'launcher', 'rocket']) {
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 }, ignoreHTTPSErrors: true });
    const errors = [];
    page.on('pageerror', (e) => errors.push(e.message));
    await page.goto(url);
    await page.waitForFunction(() => globalThis.jpGuns?.view.bubbles, null, { timeout: 30000 });
    await page.keyboard.press('KeyX');
    await page.evaluate((kind) => {
      const g = jpGuns, v = g.view, mats = JSON.parse(v.materials());
      const id = (name) => mats.find((m) => m.name === name).id;
      const x = Math.floor(g.w * 0.55), y = 18;
      if (kind === 'sand-wall') {
        v.paint(id('concrete'), x - 12, 0, x - 4, 45);
        v.paint(id('sand'), x, 0, x + 58, 44);
      } else {
        v.paint(id('concrete'), x - 8, 0, x, 80);
        v.paint(id('concrete'), x + 80, 0, x + 88, 80);
        v.paint(id('water'), x, 0, x + 80, 60);
      }
      globalThis.__shot = { x: kind === 'sand-wall' ? x - 26 : x + 40, y: kind === 'sand-wall' ? 62 : 75, shots: 0 };
    }, kind);
    await page.waitForTimeout(2500);
    await page.evaluate((kind) => {
      const g = jpGuns;
      g.pick(kind === 'sand-wall' ? 'rifle' : kind);
      g.aim = kind === 'sand-wall' ? -Math.PI / 6 : -Math.PI / 2;
      g.shoot(globalThis.__shot);
      globalThis.__records = [];
      globalThis.__timer = setInterval(() => {
        const b = JSON.parse(g.view.bubbles());
        globalThis.__records.push({ clock: performance.now(), count: b.rows.length, emitted: b.emitted, refused: b.refused, rows: b.rows.slice(0, 8) });
      }, 16);
    }, kind);
    await page.waitForTimeout(kind === 'rocket' ? 1800 : 450);
    if (kind === 'sand-wall' || kind === 'rifle') await page.locator('.pane').first().screenshot({ path: join(dir, kind === 'sand-wall' ? 'r6-sand-wall.png' : 'r6-water.png') });
    await page.waitForTimeout(1200);
    const r = await page.evaluate(() => {
      clearInterval(globalThis.__timer);
      return { samples: globalThis.__records, stats: jpGuns.stats, status: document.getElementById('status').textContent };
    });
    const peak = Math.max(...r.samples.map((r) => r.count));
    const rises = r.samples.flatMap((r) => r.rows.map((b) => b.rise_m_s));
    console.log(JSON.stringify({ kind, peak, emitted: r.stats.bubbles, refused: r.stats.bubblesRefused, riseMin: Math.min(...rises), riseMax: Math.max(...rises), errors, status: r.status }));
    if (errors.length || (kind !== 'sand-wall' && peak === 0) || r.stats.bubblesRefused > 0 || r.status.includes('runaway')) throw new Error(`${kind}: failed bubble/guard check`);
    recorded.push({ kind, ...r });
    await page.close();
  }
  writeFileSync(join(dir, 'r6-bubbles.json'), JSON.stringify(recorded));
} finally { await browser.close(); }
