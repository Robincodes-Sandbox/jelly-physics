// The shelf before the engine (pixel-game-4#523): writes public/viewer/front/early.js, the materials' names and one
// picture of all their tiles, taken from the page itself without WebGPU. Run it again when the shelf's list or a
// material's look changes. node tools/front/early.mjs [url]
import { createRequire } from 'node:module';
import { writeFileSync } from 'node:fs';
const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const url = process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/sandbox-front/?gpu=0';
const out = process.argv[3] ?? new URL('../../public/viewer/front/early.js', import.meta.url).pathname;
const browser = await chromium.launch({ args: ['--ignore-certificate-errors'] });
const stop = setTimeout(() => browser.close(), 60000);
try {
  const page = await (await browser.newContext({ ignoreHTTPSErrors: true })).newPage();
  await page.goto(url);
  await page.waitForFunction(() => globalThis.jpFront?.materials().length && !document.getElementById('app-loading'), null, { timeout: 40000 });
  const { list, sheet } = await page.evaluate(() => {
    const items = jpFront.materials(), n = items[0].tile.height, c = document.createElement('canvas');
    c.width = n * items.length; c.height = n;
    items.forEach((m, i) => c.getContext('2d').drawImage(m.tile, i * n, 0));
    return { list: items.map((m) => [m.name, m.solid ? 1 : 0]), sheet: c.toDataURL('image/webp', 0.85) };
  });
  writeFileSync(out, `// Made by tools/front/early.mjs: the shelf's materials, 1 for a solid, and their tiles in one row.\nexport const EARLY = ${JSON.stringify(list)};\nexport const sheet = '${sheet}';\n`);
  console.log(list.length, 'materials', Math.round(sheet.length / 1024), 'KB');
} finally { clearTimeout(stop); await browser.close(); }
