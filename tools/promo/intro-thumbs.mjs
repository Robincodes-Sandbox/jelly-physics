// The intro's scene thumbnails (public/viewer/intro/<scene>.webp): each built-in scene loaded in the real viewer,
// its own material poured for a few seconds where the scene asks for it, then the picture after it has run on.
//   JELLY_URL=http://127.0.0.1:<port>/ node tools/promo/intro-thumbs.mjs [scene ...]
// JELLY_URL serves this checkout's public/ with cross-origin isolation headers. Needs the Playwright Chromium on
// Metal and Python with Pillow (this ffmpeg has no WebP encoder).
import { createRequire } from 'node:module';
import { mkdirSync } from 'node:fs';
import { execFileSync } from 'node:child_process';

// scene: [x, y] where the pour goes, as shares of the canvas from its top left; the scene's own material
export const THUMBS = {
  mill: [0.5, 0.12], rotors: [0.5, 0.12], pegs: [0.5, 0.1], lagoon: [0.12, 0.2],
  chamber: [0.2, 0.2], spillway: [0.12, 0.15], levels: [0.15, 0.08], platforms: [0.5, 0.08],
};
const root = new URL('../..', import.meta.url).pathname;
const base = process.env.JELLY_URL || 'http://127.0.0.1:8863/';
const names = process.argv.length > 2 ? process.argv.slice(2) : Object.keys(THUMBS);
const tmp = `${root}target/intro/thumbs/`;
mkdirSync(tmp, { recursive: true });
const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const browser = await chromium.launch({ channel: 'chromium', args: ['--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'] });
try {
  for (const name of names) {
    const [fx, fy] = THUMBS[name];
    const page = await browser.newPage({ viewport: { width: 1280, height: 760 }, ignoreHTTPSErrors: true });
    page.on('pageerror', (e) => console.error(name, e.message));
    await page.goto(new URL(`?setup=@${name}`, base).href);
    await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading') && document.querySelector('.pane canvas'), null, { timeout: 30000 });
    await page.waitForTimeout(1500);
    await page.addStyleTag({ content: 'header,#tools,.win,#app-credit,#hint-win,.res-lbl,.pane .label{visibility:hidden!important}' });
    const canvas = page.locator('.pane canvas:not(.over)');
    const box = await canvas.boundingBox();
    await page.mouse.move(box.x + box.width * fx, box.y + box.height * fy);
    await page.mouse.down();
    await page.waitForTimeout(3000);
    await page.mouse.up();
    await page.mouse.move(0, 0);
    await page.waitForTimeout(2500);
    const png = `${tmp}${name}.png`;
    await page.screenshot({ path: png, clip: box });
    execFileSync('python3', ['-c', 'import sys; from PIL import Image; im = Image.open(sys.argv[1]).convert("RGB"); w = 400; im.resize((w, round(im.height * w / im.width)), Image.LANCZOS).save(sys.argv[2], quality=78, method=6)', png, `${root}public/viewer/intro/${name}.webp`]);
    console.log(name, await page.evaluate(() => document.getElementById('status').textContent));
    await page.close();
  }
} finally { await browser.close(); }
