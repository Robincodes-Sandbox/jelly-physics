// Stills of the tools column for the palette list: the hose's materials, the weapons, and heat.
// node tools/palette-shot.mjs [base] [--out dir]
import { chromium } from 'playwright';
const base = process.argv[2]?.startsWith('http') ? process.argv[2] : 'https://pixel-game-4.projects.localhost/';
const out = process.argv.includes('--out') ? process.argv[process.argv.indexOf('--out') + 1] : '/tmp/palshot';
const browser = await chromium.launch({ args: ['--enable-unsafe-webgpu'] });
for (const [w, h] of [[1600, 1000], [1366, 768]]) {
  const page = await browser.newPage({ viewport: { width: w, height: h } });
  page.on('pageerror', (e) => console.log('pageerror', e.message));
  await page.goto(base, { waitUntil: 'networkidle' });
  await page.waitForSelector('#palette button');
  await page.waitForTimeout(800);
  const m = await page.evaluate(() => {
    const t = document.getElementById('tools'), p = document.getElementById('palette');
    const bs = [...p.querySelectorAll('button')];
    return { toolsOverflow: t.scrollHeight - t.clientHeight, paletteH: p.clientHeight, paletteScroll: p.scrollHeight,
      rows: bs.length, texts: bs.slice(0, 3).map((b) => b.textContent), tile: !!bs[0].style.getPropertyValue('--tile'),
      sw: [...new Set(bs.map((b) => { const r = b.querySelector('.sw')?.getBoundingClientRect(); return r ? `${r.width}x${r.height}` : 'none'; }))] };
  });
  console.log(w, h, JSON.stringify(m));
  await page.locator('#tools').screenshot({ path: `${out}/tools-${w}x${h}.png` });
  await page.keyboard.press('KeyX');
  await page.waitForTimeout(300);
  await page.locator('#tools').screenshot({ path: `${out}/guns-${w}x${h}.png` });
  await page.close();
}
await browser.close();
