// #510 with something that does smoke: oil poured, lit, then Clear, and again then a new scene. Pictures before and after.
import { createRequire } from 'node:module';
import { mkdirSync } from 'node:fs';
const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const O = '/tmp/jelly2/smoke'; mkdirSync(O, { recursive: true });
const b = await chromium.launch({ channel: 'chromium', args: ['--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal', '--ignore-certificate-errors'] });
const stop = setTimeout(() => { console.log('85 s, stopping'); b.close(); }, 85000);
try {
  const p = await b.newPage({ viewport: { width: 1440, height: 900 } }), W = (ms) => p.waitForTimeout(ms);
  p.on('pageerror', (e) => console.log('ERROR', e.message));
  await p.goto(process.argv[2]); await p.waitForFunction(() => globalThis.jpFront?.state().shown, null, { timeout: 30000 });
  const r = await p.locator('.pane canvas').first().boundingBox(), hold = async (x, y, ms) => { await p.mouse.move(r.x + r.width * x, r.y + r.height * y); await p.mouse.down(); await W(ms); await p.mouse.up(); };
  const click = (s) => p.locator(s).first().click({ timeout: 3000 }), shot = (n) => p.screenshot({ path: `${O}/${n}.png` });
  for (const end of ['clear', 'scene']) {
    await click('[data-act=clear]'); await W(500);
    if (end === 'clear') await shot('empty');
    await click('#shelf [data-pick=oil]'); await click('[data-act=pour]'); await hold(.5, .7, 2500); await W(800);
    await click('[data-act=spark]'); await hold(.5, .97, 1200); await W(2500); await shot(`${end}-burning`);
    if (end === 'clear') await click('[data-act=clear]'); else { await p.getByText('Scenes', { exact: true }).first().click(); await W(400); await p.locator('[data-setup], [data-scene]').first().click({ timeout: 3000 }); }
    await W(500); await shot(`${end}-after`); await W(2000); await shot(`${end}-later`);
  }
} finally { clearTimeout(stop); await b.close(); }
