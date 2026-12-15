// Comprehensive headless Chromium (Metal/WebGPU) verification for the uploadable simple viewer:
// - Desktop (1400x900), short wide (1720x660), phone portrait (390x844 touch), phone landscape (844x390 touch)
// - Canvas rect vs viewport coverage in every layout
// - Hidden developer controls & keys, quality label & phone low default, backdrop dropdown, x2.5 scale
// - Every material's tool mapping and each tool's offered material list
// - 3-layer right-click wheel
// - Pause sign: manual pause, guard pause (via stubbed body_speed reading), and 3rd guard pause restart dialog
// - Mobile circle materials button + scrollable modal, labelled tool buttons, size/strength/direction drag dial
// - Zero page errors, console errors, or failed requests
//
// Usage: node tools/upload-check.mjs [url] [--shots <dir>]
import { createRequire } from 'node:module';
import { mkdirSync } from 'node:fs';
import { join } from 'node:path';

const require = createRequire('/Users/robin/Projects/node_modules/');
const { chromium } = require('playwright');

const args = process.argv.slice(2);
const shotsIdx = args.indexOf('--shots');
const shotsDir = shotsIdx >= 0 ? args[shotsIdx + 1] : null;
const url = args.find((a, i) => !a.startsWith('--') && (shotsIdx < 0 || i !== shotsIdx + 1)) ?? 'https://pixel-game-4-upload.projects.localhost/';
if (shotsDir) mkdirSync(shotsDir, { recursive: true });

const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--ignore-certificate-errors', '--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});

const webgpuInvalid = /While (validating|calling) \[|\[Invalid |exceeds the maximum per-stage limit/;
const results = [];
let ok = true;
const check = (name, pass, got) => {
  results.push(`${pass ? 'ok  ' : 'MISS'}  ${name}${got === undefined ? '' : `  (${typeof got === 'string' ? got : JSON.stringify(got)})`}`);
  if (!pass) ok = false;
};

async function openPage(opts) {
  const ctx = await browser.newContext({ ignoreHTTPSErrors: true, ...opts });
  const page = await ctx.newPage();
  const errors = [];
  const failed = [];
  page.on('console', (m) => { if (m.type() === 'error' || (m.type() === 'warning' && webgpuInvalid.test(m.text()))) errors.push(m.text().split('\n')[0]); });
  page.on('pageerror', (e) => errors.push(`pageerror: ${e.message}`));
  page.on('requestfailed', (r) => failed.push(`${r.url()} (${r.failure()?.errorText})`));
  page.on('response', (r) => { if (r.status() >= 400) failed.push(`${r.status()} ${r.url()}`); });
  await page.goto(url);
  await page.waitForSelector('.pane canvas:not(.over)', { timeout: 15000 });
  await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
  await page.waitForTimeout(300);
  return { ctx, page, errors, failed };
}

async function checkCanvasCovers(page, label, vw, vh) {
  const info = await page.evaluate(() => {
    const c = document.querySelector('.pane canvas:not(.over)');
    const r = c.getBoundingClientRect();
    const margin = document.getElementById('margin');
    return { left: +r.left.toFixed(1), top: +r.top.toFixed(1), right: +r.right.toFixed(1), bottom: +r.bottom.toFixed(1), w: +r.width.toFixed(1), h: +r.height.toFixed(1), vw: innerWidth, vh: innerHeight, hasMargin: !!margin };
  });
  const covers = info.left <= 0.5 && info.top <= 0.5 && info.right >= vw - 0.5 && info.bottom >= vh - 0.5 && !info.hasMargin;
  check(`${label}: canvas covers ${vw}x${vh} with no margin`, covers, info);
}

const shot = async (page, name) => { if (shotsDir) await page.screenshot({ path: join(shotsDir, name) }); };

try {
  // 1. Desktop 1400x900
  {
    const { ctx, page, errors, failed } = await openPage({ viewport: { width: 1400, height: 900 } });
    await checkCanvasCovers(page, 'desktop 1400x900', 1400, 900);
    await shot(page, '01-desktop-load.png');

    const ui = await page.evaluate(() => {
      const hidden = (sel) => { const e = document.querySelector(sel); return !e || getComputedStyle(e).display === 'none' || e.hidden; };
      return {
        simple: document.body.classList.contains('simple'),
        scale: jpDebug.scale(),
        start: document.getElementById('start').value,
        resLbl: document.getElementById('res-lbl')?.textContent,
        backdrops: [...document.querySelectorAll('#bkd [role=option]')].map((b) => b.dataset.value),
        toolsW: Math.round(document.getElementById('tools').getBoundingClientRect().width),
        hiddenAll: ['#scl', '#smooth', '#scn', 'footer', '#map-temp', '#map-pressure', '#hdr', '#m-heat', '#m-gun', '#shape-set'].every(hidden),
        introVisible: !!document.querySelector('#intro-card [role=dialog]'),
        introText: document.getElementById('intro-card')?.textContent ?? '',
      };
    });
    check('desktop: simple mode, x2.5 scale, empty start', ui.simple && ui.scale === 2.5 && ui.start === 'empty', { simple: ui.simple, scale: ui.scale, start: ui.start });
    check('desktop: quality label present', ui.resLbl === 'quality', ui.resLbl);
    check('desktop: 13 backdrop choices in the dropdown', ui.backdrops.length === 13 && ui.backdrops.includes('forest'), ui.backdrops);
    check('desktop: left panel width stays 316px', ui.toolsW === 316, ui.toolsW);
    check('desktop: developer controls hidden', ui.hiddenAll);
    check('desktop: first visit offers Workshop scenes', ui.introVisible && /Sand mill/.test(ui.introText) && /Water wheels/.test(ui.introText) && (ui.introText.match(/Load this/g) || []).length === 10);

    // Check "don't show again" persists across reload, and ? button still opens unified controls modal.
    await page.check('#intro-dont-show');
    await page.click('#intro-card .jp-m-ok');
    check('desktop: intro card dismisses visually', await page.evaluate(() => !document.getElementById('intro-card')));
    await page.reload();
    await page.waitForSelector('.pane canvas:not(.over)', { timeout: 15000 });
    await page.waitForFunction(() => !document.getElementById('status').textContent.startsWith('loading'), null, { timeout: 30000 });
    check('desktop: "don\'t show again" keeps intro hidden on reload', await page.evaluate(() => !document.getElementById('intro-card')));
    await page.click('#help-btn');
    check('desktop: ? button opens unified controls modal', await page.evaluate(() => !!document.querySelector('#controls-modal .jp-modal')));
    await page.keyboard.press('Escape');
    check('desktop: Escape closes controls modal', await page.evaluate(() => !document.getElementById('controls-modal')));

    // P is the vessel stress map shortcut in the simple viewer.
    for (const key of ['KeyH', 'KeyX', 'KeyT', 'KeyY']) await page.keyboard.press(key);
    const afterKeys = await page.evaluate(() => ({
      mode: jpDebug.pad().mode,
      temp: document.getElementById('map-temp').getAttribute('aria-pressed'),
      pres: document.getElementById('map-pressure').getAttribute('aria-pressed'),
      hdr: document.getElementById('hdr').getAttribute('aria-pressed'),
    }));
    check('desktop: hidden keys H X T Y do nothing', afterKeys.mode === 'drop' && afterKeys.temp === 'false' && afterKeys.pres === 'false' && afterKeys.hdr === 'false', afterKeys);

    for (const state of ['true','false']) {
      await page.keyboard.press('KeyP');
      check('P toggles vessel stress to '+state, await page.getAttribute('#map-pressure','aria-pressed')===state);
    }

    // Every material: read offered list per tool, and tool selected when picking each material.
    const lists = {};
    for (const [m, id] of [['drop', '#m-drop'], ['draw', '#m-draw'], ['fall', '#m-fall'], ['erase', '#m-erase']]) {
      await page.click(id);
      lists[m] = await page.evaluate(() => [...document.querySelectorAll('#palette button')].map((b) => b.textContent));
    }
    check('materials list in fixed (draw) is solids only', lists.draw.join(',') === 'wood,steel,concrete,packed soil', lists.draw);
    check('materials list in hose offers the 32 loose materials', lists.drop.length === 32 && !lists.drop.some(n=>lists.draw.includes(n)), lists.drop.length);
    check('materials list in fall has all 36 materials', lists.fall.length === 36 && [...lists.draw,...lists.drop].every(n=>lists.fall.includes(n)), lists.fall.length);
    check('materials list in erase has all 36 materials', lists.erase.length === 36 && lists.fall.every(n=>lists.erase.includes(n)), lists.erase.length);

    // Check the liquid and solid palettes separately.
    const SOLIDS = new Set(['wood', 'steel', 'concrete', 'packed soil']);
    const mappingMismatches = [];
    for (const name of lists.fall) {
      await page.click(SOLIDS.has(name)?'#m-draw':'#m-drop');
      await page.evaluate((n) => {
        const b = [...document.querySelectorAll('#palette button')].find((x) => x.textContent === n);
        b.click();
      }, name);
      const got = await page.evaluate(() => ({ mode: jpDebug.pad().mode, material: jpDebug.pad().material }));
      const wantMode = SOLIDS.has(name) ? 'draw' : 'drop';
      if (got.mode !== wantMode || got.material !== name) mappingMismatches.push({ name, wantMode, got });
    }
    check('every material selects hose (sprayable) or fixed (solid)', mappingMismatches.length === 0, mappingMismatches.length ? mappingMismatches : `36/36 ok (32 drop, 4 draw)`);

    // Fall mode keeps fall on liquid, grain, and solid, and spawns falling matter.
    await page.click('#m-fall');
    const fallOk = [];
    for (const name of ['water', 'sand', 'wood']) {
      await page.evaluate((n) => [...document.querySelectorAll('#palette button')].find((x) => x.textContent === n).click(), name);
      fallOk.push(await page.evaluate(() => `${jpDebug.pad().mode}:${jpDebug.pad().material}`));
    }
    check('fall mode stays in fall for liquid, grain and solid', fallOk.join(',') === 'fall:water,fall:sand,fall:wood', fallOk);
    // Draw a wood falling block and verify a rigid body is created (or particles for sand).
    await page.mouse.move(700, 260);
    await page.mouse.down();
    await page.mouse.move(760, 290, { steps: 6 });
    await page.mouse.up();
    await page.waitForTimeout(250);
    const bodyTrace = await page.evaluate(() => jpDebug.view()?.body_trace() ?? '');
    check('fall mode with solid spawns a falling rigid body', bodyTrace.includes('body '), bodyTrace.split('\n')[0]);

    // 3-layer right-click wheel
    await page.click('#m-drop');
    await page.mouse.click(750, 420, { button: 'right' });
    await page.waitForTimeout(100);
    const rState = await page.evaluate(() => jpDebug.radial());
    check('right-click wheel opens with 3 rings (10+10+16)', rState.open && rState.rings.length === 3 && rState.rings.map((r) => r.length).join(',') === '10,10,16', rState.rings.map((r) => r.length));
    await shot(page, '02-desktop-wheel.png');
    // Pick a material directly from ring 3 (top sector of ring 3 = concrete at angle 0, radius ~198 above center).
    await page.mouse.click(750, 420 - 198, { button: 'left' });
    await page.waitForTimeout(100);
    const afterWheel = await page.evaluate(() => ({ open: jpDebug.radial().open, mode: jpDebug.pad().mode, material: jpDebug.pad().material }));
    check('clicking ring 3 sector selects material and closes wheel', !afterWheel.open && afterWheel.material === 'concrete' && afterWheel.mode === 'draw', afterWheel);

    // Pause sign: manual pause, guard pause #1, #2, #3 -> stuck restart dialog!
    await page.keyboard.press('Space');
    await page.waitForTimeout(100);
    const manPause = await page.evaluate(() => ({
      visible: !document.getElementById('pause-sign').hidden,
      title: document.getElementById('pause-title').textContent,
      why: document.getElementById('pause-why').textContent,
      guardClass: document.getElementById('pause-sign').classList.contains('guard'),
    }));
    check('manual pause shows centered PAUSED sign with no guard error', manPause.visible && manPause.title === 'PAUSED' && !manPause.why && !manPause.guardClass, manPause);
    await shot(page, '03-desktop-pause-manual.png');
    await page.keyboard.press('Space');
    await page.waitForTimeout(100);
    check('resuming hides pause sign', await page.evaluate(() => document.getElementById('pause-sign').hidden));

    // Trip the real guard code path with a stubbed body_speed reading (never stalling the GPU).
    const tripGuard = async () => {
      await page.evaluate(() => {
        const v = jpDebug.view();
        Object.defineProperty(v, 'body_speed', { value: () => 999, configurable: true });
      });
      await page.waitForFunction(() => jpDebug.pad().paused === true, null, { timeout: 3000 });
      await page.evaluate(() => { delete jpDebug.view().body_speed; });
    };

    await tripGuard();
    const g1 = await page.evaluate(() => ({
      visible: !document.getElementById('pause-sign').hidden,
      why: document.getElementById('pause-why').textContent,
      guardClass: document.getElementById('pause-sign').classList.contains('guard'),
      askHidden: document.getElementById('ask').hidden,
      st: jpDebug.pause(),
    }));
    check('guard pause #1 shows PAUSED + plain-English reason, no restart dialog', g1.visible && g1.guardClass && /unstable speed/i.test(g1.why) && g1.askHidden && g1.st.streak === 1, g1);
    await shot(page, '04-desktop-pause-guard.png');

    await page.keyboard.press('Space');
    await tripGuard();
    const g2 = await page.evaluate(() => ({ askHidden: document.getElementById('ask').hidden, st: jpDebug.pause() }));
    check('guard pause #2 increments streak to 2, no restart dialog yet', g2.askHidden && g2.st.streak === 2, g2);

    await page.keyboard.press('Space');
    await tripGuard();
    const g3 = await page.evaluate(() => ({
      askOpen: !document.getElementById('ask').hidden,
      askText: document.getElementById('ask-text').textContent,
      yesText: document.getElementById('ask-yes').textContent,
    }));
    check('guard pause #3 opens stuck restart dialog', g3.askOpen && /stuck/i.test(g3.askText) && /restart/i.test(g3.askText), g3);
    await shot(page, '05-desktop-guard-stuck.png');
    await page.click('#ask-yes');
    await page.waitForTimeout(400);
    const afterRestart = await page.evaluate(() => ({ paused: jpDebug.pad().paused, askHidden: document.getElementById('ask').hidden, signHidden: document.getElementById('pause-sign').hidden }));
    check('confirming stuck dialog restarts and resumes cleanly', !afterRestart.paused && afterRestart.askHidden && afterRestart.signHidden, afterRestart);

    check('desktop 1400x900: zero errors & failed requests', errors.length === 0 && failed.length === 0, { errors, failed });
    await ctx.close();
  }

  // 2. Short wide desktop 1720x660
  {
    const { ctx, page, errors, failed } = await openPage({ viewport: { width: 1720, height: 660 } });
    await checkCanvasCovers(page, 'short wide 1720x660', 1720, 660);
    await page.keyboard.press('Escape');
    await page.click('#bkd .drop-btn');
    await page.click('#bkd [role=option][data-value="mountain"]');
    await page.waitForTimeout(150);
    await shot(page, '06-desktop-1720x660.png');
    check('short wide 1720x660: zero errors & failed requests', errors.length === 0 && failed.length === 0, { errors, failed });
    await ctx.close();
  }

  // 3. Phone portrait 390x844 with touch
  {
    const { ctx, page, errors, failed } = await openPage({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });
    await checkCanvasCovers(page, 'phone portrait 390x844', 390, 844);
    await shot(page, '07-phone-portrait.png');

    const mob = await page.evaluate(() => {
      const mat = document.getElementById('mob-mat');
      const mr = mat?.getBoundingClientRect();
      const cv = document.querySelector('.pane canvas:not(.over)');
      const tools = ['#mob-drop', '#mob-draw', '#mob-fall', '#mob-erase'].map((id) => {
        const el = document.querySelector(id);
        return { id, svg: !!el?.querySelector('svg'), label: el?.querySelector('.m-lbl')?.textContent };
      });
      return {
        phone: document.body.classList.contains('phone'),
        simple: document.body.classList.contains('simple'),
        quality: document.querySelector('#res .now')?.textContent,
        oldToolsHidden: getComputedStyle(document.getElementById('tools')).display === 'none',
        matSquare: mr && mr.width > mr.height && getComputedStyle(mat).borderRadius === '0px' && mat.querySelector('.mat-lbl')?.textContent === 'material' && mat.style.getPropertyValue('--tile').startsWith('url('),
        surfaceW: cv?.width,
        backdropSeries: globalThis.jpBackdrop?.series?.length ?? 0,
        tools,
      };
    });
    check('phone portrait: phone+simple on, defaults to low quality, old tools strip gone', mob.phone && mob.simple && mob.quality === 'low' && mob.oldToolsHidden, mob);
    check('phone portrait: surface capped at dpr=1 and backdrop animates', mob.surfaceW <= 1600 && mob.backdropSeries > 0, { surfaceW: mob.surfaceW, backdropSeries: mob.backdropSeries });
    check('phone portrait: square wider material button with "material" label', mob.matSquare);
    check('phone portrait: 4 tool buttons with icon + text labels', mob.tools.every((t) => t.svg && t.label) && mob.tools.map((t) => t.label).join(',') === 'hose,fixed,fall,erase', mob.tools);

    // The guide owns first launch. The original three-step tour stays available from controls.
    await page.tap('#intro-card .jp-m-ok');
    await page.tap('#help-btn');
    await page.getByRole('button',{name:'show tour'}).tap();
    for (const [idx, expectedId, targetSel, shotName] of [
      [0, 'material', '#mob-mat', '07a-phone-tour-1.png'],
      [1, 'tools', '#mob-drop', '07b-phone-tour-2.png'],
      [2, 'brush', '#mob-tune-btn', '07c-phone-tour-3.png'],
    ]) {
      await page.waitForTimeout(150);
      const t = await page.evaluate((sel) => {
        const spot = document.getElementById('mob-tour-spot')?.getBoundingClientRect();
        const arr = document.getElementById('mob-tour-arrow')?.getBoundingClientRect();
        const card = document.getElementById('mob-tour-card')?.getBoundingClientRect();
        const tgt = document.querySelector(sel)?.getBoundingClientRect();
        const gif = document.querySelector('#mob-tour-card .tour-gif');
        const title = document.querySelector('#mob-tour-card .jp-m-title')?.textContent ?? '';
        const text = document.querySelector('#mob-tour-card .tour-text')?.textContent ?? '';
        return {
          title,
          textLen: text.length,
          gifLoaded: !!gif && gif.complete && gif.naturalWidth >= 160 && gif.src.endsWith('.gif'),
          spotCoversTarget: !!(spot && tgt && spot.left <= tgt.left + 1 && spot.top <= tgt.top + 1 && spot.right >= tgt.right - 1 && spot.bottom >= tgt.bottom - 1),
          arrowBelowSpot: !!(arr && spot && arr.top >= spot.bottom - 2 && arr.top <= spot.bottom + 18),
          cardInView: !!(card && card.left >= 0 && card.right <= window.innerWidth + 1 && card.bottom <= window.innerHeight + 1),
        };
      }, targetSel);
      check(`phone tour step ${idx + 1} (${expectedId}): spotlight, arrow, GIF and card visible`,
        t.gifLoaded && t.spotCoversTarget && t.arrowBelowSpot && t.cardInView && t.textLen > 30, t);
      await shot(page, shotName);
      await page.tap('#mob-tour-card .tour-next');
    }
    await page.waitForTimeout(80);
    check('phone tour closes after step 3', await page.evaluate(() => !document.getElementById('mob-tour')));

    // Tap square materials button -> large scrollable modal opens
    await page.tap('#mob-mat');
    await page.waitForTimeout(150);
    const matModal = await page.evaluate(() => {
      const m = document.getElementById('mob-mat-modal');
      const body = m?.querySelector('.jp-m-body');
      const rows = [...(m?.querySelectorAll('.mob-mat-row') ?? [])].map((r) => r.dataset.material);
      return { open: !!m, scrollable: body ? body.scrollHeight > body.clientHeight : false, count: rows.length };
    });
    check('phone: materials button opens scrollable modal with all 32 loose materials', matModal.open && matModal.scrollable && matModal.count === 32, matModal);
    await shot(page, '08-phone-materials.png');

    // Pick lava -> modal closes and selects lava on hose
    await page.tap('.mob-mat-row[data-material="lava"]');
    await page.waitForTimeout(100);
    const afterMat = await page.evaluate(() => ({ open: jpDebug.mobile().materialsOpen, mode: jpDebug.pad().mode, material: jpDebug.pad().material }));
    check('phone: picking material closes modal and sets tool+material', !afterMat.open && afterMat.mode === 'drop' && afterMat.material === 'lava', afterMat);

    // Switch to fixed -> materials modal offers solids only (no water)
    await page.tap('#mob-draw');
    await page.tap('#mob-mat');
    await page.waitForTimeout(100);
    const fixedMats = await page.evaluate(() => [...document.querySelectorAll('#mob-mat-modal .mob-mat-row')].map((r) => r.dataset.material));
    check('phone: fixed mode materials modal offers solids only', fixedMats.join(',') === 'wood,steel,concrete,packed soil', fixedMats);
    await page.tap('#mob-mat-modal .jp-m-x');

    // Tap size/aim control -> panel opens with size, strength, temperature, and draggable circular direction dial
    await page.tap('#mob-drop');
    await page.tap('#mob-tune-btn');
    await page.waitForTimeout(100);
    check('phone: tapping size/aim opens brush & hose panel', await page.evaluate(() => jpDebug.mobile().tuneOpen));
    const tempBefore = await page.evaluate(() => document.querySelector('#mob-temp')?.nextElementSibling?.textContent);
    const tempBox = await page.locator('#mob-temp').boundingBox();
    await page.mouse.click(tempBox.x + tempBox.width * 0.85, tempBox.y + tempBox.height / 2);
    await page.waitForTimeout(80);
    const tempAfter = await page.evaluate(() => [document.querySelector('#mob-temp')?.nextElementSibling?.textContent, document.getElementById('temp-s-v')?.textContent]);
    check('phone: temperature slider updates spawn temperature', tempAfter[0] !== tempBefore && tempAfter[0] === tempAfter[1], { before: tempBefore, after: tempAfter });
    const dialBox = await page.locator('#mob-dial').boundingBox();
    // Drag dial handle to the right (+90 deg)
    await page.mouse.move(dialBox.x + dialBox.width / 2, dialBox.y + dialBox.height * 0.85);
    await page.mouse.down();
    await page.mouse.move(dialBox.x + dialBox.width * 0.9, dialBox.y + dialBox.height / 2, { steps: 6 });
    await page.mouse.up();
    await page.waitForTimeout(100);
    const aimAfter = await page.evaluate(() => ({ aim: +jpDebug.pad().aim.toFixed(2), txt: document.getElementById('mob-dir-val').textContent }));
    check('phone: dragging direction handle aims hose right (+90 deg)', Math.abs(aimAfter.aim - Math.PI / 2) < 0.2, aimAfter);
    await shot(page, '09-phone-dial.png');

    check('phone portrait 390x844: zero errors & failed requests', errors.length === 0 && failed.length === 0, { errors, failed });
    await ctx.close();
  }

  // 4. Phone landscape 844x390 with touch
  {
    const { ctx, page, errors, failed } = await openPage({ viewport: { width: 844, height: 390 }, hasTouch: true, isMobile: true });
    await checkCanvasCovers(page, 'phone landscape 844x390', 844, 390);
    await page.waitForTimeout(120);
    await page.tap('#intro-card .jp-m-ok');
    await page.tap('#help-btn');
    await page.getByRole('button',{name:'show tour'}).tap();
    await shot(page, '10-phone-landscape-tour.png');
    const lTour = await page.evaluate(() => {
      const card = document.getElementById('mob-tour-card')?.getBoundingClientRect();
      return { open: !!card, inView: !!card && card.bottom <= window.innerHeight + 1 };
    });
    check('phone landscape 844x390: tour modal fits in viewport', lTour.open && lTour.inView, lTour);
    await page.tap('#mob-tour-card .jp-m-x');
    await page.waitForTimeout(100);
    await shot(page, '10-phone-landscape.png');
    check('phone landscape 844x390: zero errors & failed requests', errors.length === 0 && failed.length === 0, { errors, failed });
    await ctx.close();
  }
} catch (e) {
  results.push(`MISS  exception: ${e.message.slice(0,420)}`);
  ok = false;
}

for (const r of results) console.log(r);
await browser.close();
process.exit(ok ? 0 : 1);
