// Viewer shell: one scene at the 1.5 cm play pixel (ADR 0015), stepped at 60 ticks a simulated second, with the
// pointer as a tool. When the ticks cost more than real time, simulated time slows and the status line says so; no
// tick is skipped. The three-size comparison lives in the report. The GPU solver runs the scenes it takes when the
// browser has WebGPU (gpu.js); everything else runs the CPU reference in wasm.

import * as workshop from './workshop.js';
import { enabled, filterPlacements } from './flags.js';
import * as gpu from './gpu.js';
import * as cpu from './cpu.js';
import { along, Stroke, drawOverlay, download } from './tools.js';
import { openRadial } from './radial.js';
import { openLayeredRadial, layeredRadialState } from './radial-layers.js';
import * as gamepad from './gamepad.js';
import * as rings from './wheel.js';
import * as menu from './menu.js';
import * as phone from './phone.js';
import { STARTS, LAYOUTS, apply } from './starts.js';
import * as control from './control.js';
import * as match from './match.js';
import * as machines from './machines.js';
import * as characters from './characters.js';
import './figure2.js';
import * as session from './session.js';
import { Replay } from './record.js';
import * as prefs from './prefs.js';
import * as hose from './hose.js';
import * as cursor from './cursor.js';
import * as film from './frames.js';
import * as backdrop from './backdrop.js';
import * as margin from './margin.js';
import * as materials from './materials.js';
import { screen } from './screen.js';
import * as twin from './twinpeaks.js';
import * as namecard from './namecard.js';
import * as icons from './icons.js';
import { tiles } from './tiles.js';
import { slider } from './slider.js';
import { dropdown } from './dropdown.js';
import { Guns } from './guns.js';
import { watts } from './laser.js';
import * as shapes from './shapes.js';
import * as settle from './settle.js';
import * as simple from './simple.js';
import * as modal from './modal.js';
import * as pauseSign from './pause.js';
import * as mobile from './mobile.js';
import * as crash from './crash.js';
import * as setups from './setups.js';
import { layPlayground, PLAYGROUNDS } from './playgrounds.js';
import * as front from './front/front.js';
import * as grade from './front/quality.js';

// The sandbox's pixels per play pixel (the pixel select; other scenes 1) and their size: the box keeps its metres.
// SCALE is the world scale (pixel-game-4#218): the play pixel is 1.5 cm times it, the sandbox the same pixels.
let DENSITY = 1, SIZE = 0.015, SCALE = 1;
const PLAY_M = 0.015;
// The scene (the sandbox unless a save or a replay says otherwise), the solver path (WebGPU when the browser has it,
// ?gpu=0 or a failure the CPU) and the sandbox's pixels per play pixel from the resolution buttons.
const SCENES = { 0: 'dam break', 1: 'sand pour', 2: 'strata', 3: 'sandbox', 4: 'topple' };
let scene = '3', path = 'webgpu', density = '1', scale = '2.5';
// The public page sizes the brush freely (front/); the workbench steps through the select's sizes.
const brushPx = () => front.ON ? Math.max(1, Math.round(front.size() * DENSITY)) : Number($('brush').value) * DENSITY;
// The heat tool (warm, cool, fire), live since pixel-game-4#54 merged.
const HEAT_TOOL = true;
const WHEEL_STEP_PX = 60;
let wheel = 0;
const TICK_S = 1 / 60, BUDGET_MS = 12;
// A held pointer pours one row a tick: at 60 rows/s and 1.5 cm the stream leaves at 0.9 m/s, a tap running.
const ROWS_PER_S = 60;
// The pixel in cm under a metre, else in m: 1.5 cm, 15 cm, 1.5 m, 15 m.
const pixelLabel = m => m < 1 ? `${+(m * 100).toPrecision(3)} cm` : `${+m.toPrecision(3)} m`;

// ?threads=n sizes the CPU build's pool, default 4; ?threads=1 takes the single-threaded build (cpu.js).
// On phones with WebGPU available, keep CPU wasm single-threaded so iOS Safari does not spawn 4 idle workers + 1 GiB SharedArrayBuffer.
const qParams = new URLSearchParams(location.search);
const phoneGpu = phone.on && 'gpu' in navigator && qParams.get('gpu') !== '0';
const want = Number(qParams.get('threads') ?? (phoneGpu ? 1 : Math.min(4, navigator.hardwareConcurrency || 1)));
const [jp, THREADS] = await cpu.load(want).catch((e) => {
  document.getElementById('status').textContent = e.message;
  throw e;
});
const $ = (id) => document.getElementById(id);
simple.setup();
phone.setup();
simple.mountQualityLabel();
materials.init({ jp, gpu, ask: (...a) => ask(...a), restart: () => start() });
const LIGHT_OFF = new URLSearchParams(location.search).get('light') === '0';
const METRICS = new URLSearchParams(location.search).get('metrics') === '1';
// ?aa=off|epx|slopes|contours: the smoothing rule while smoothing is on (pixel-game-4#157), to compare them.
const AA = ['off', 'epx', 'slopes', 'contours'].indexOf(new URLSearchParams(location.search).get('aa') ?? '');
// ?tonemap=aces|agx: the curve HDR draws with (pixel-game-4#195), AgX unless asked.
const TONEMAP = new URLSearchParams(location.search).get('tonemap') === 'aces' ? 1 : 2;
const metrics = METRICS ? await import('./metrics.js').then((m) => m.create(jp)) : { n: 0 };
const { record, plot } = metrics;
if (METRICS) $('csv').hidden = false;
$('csv').onclick = () => download(metrics.csv(), `${stem()}-metrics.csv`);

let pane = null;
// Why the last scene is not on the GPU path, for the status line; and a counter that lets a later start win.
let gpuWhy = '';
let starting = 0;
let paused = false;
let owed = 0;
let last = performance.now();
let simSpent = 0, realSpent = 0;
let material = 0;
// The tool mode (tools.js), the material picked in each, the stroke being drawn and the
// overlay it shows on; the overlay redraws when `dirty`.
if (twin.ON) prefs.scope('twinpeaks');
else if (front.ON) prefs.scope('front');
else if (simple.ON) prefs.scope('simple');
// The name card on a pick (#212), the Twin Peaks mode's for now.
if (twin.ON) namecard.enable();
const saved = prefs.load();
const blobOptions = $('blob-options');
const blobSize = blobOptions.querySelector('[data-blob-size]');
const blobPressure = blobOptions.querySelector('[data-blob-pressure]');
function bindPressure(input) {
  input.value = blobPressure.value;
  input.oninput = () => {
    blobPressure.value = input.value;
    for (const el of [input, blobPressure]) {
      el.nextElementSibling.value = input.value + '%';
      el.setAttribute('aria-valuetext', input.value + '%');
    }
  };
  input.oninput();
}
blobPressure.value = String(saved.blob?.pressure ?? 250);
bindPressure(blobPressure);
const blobColour = blobOptions.querySelector('[data-blob-colour]');
const blobShape = blobOptions.querySelector('[data-blob-shape]');
const entityKind = blobOptions.querySelector('[data-entity-kind]');
const gelatinFill = blobOptions.querySelector('[data-gelatin-fill]');
const gelatinSize = blobOptions.querySelector('[data-gelatin-size]');
gelatinSize.value = String(saved.blob?.gelatinSize ?? 0);
let gelatinLiquid = saved.blob?.fill ?? 'jelly';
gelatinFill.onchange = () => { gelatinLiquid = gelatinFill.value; };
blobSize.value = String(saved.blob?.size ?? 1);
blobColour.checked = saved.blob?.random ?? true;
blobShape.value = String(saved.blob?.shape ?? 0);
filterPlacements(entityKind);
entityKind.value = saved.blob?.kind ?? 'blob';
if (!entityKind.value) entityKind.value = 'blob';
function showEntityOptions(panel, kind) {
  workshop.options(panel,kind);
  for (const row of panel.querySelectorAll('[data-blob-only]')) row.hidden = kind !== 'blob' || (!enabled('pressure') && !!row.querySelector('[data-blob-pressure]'));
  for (const row of panel.querySelectorAll('[data-gelatin-only]')) row.hidden = kind !== 'gelatin';
}
entityKind.onchange = () => showEntityOptions(blobOptions, entityKind.value);
showEntityOptions(blobOptions, entityKind.value);

function mobileBlobOptions() {
  const options = blobOptions.cloneNode(true);
  options.removeAttribute('id');
  bindPressure(options.querySelector('[data-blob-pressure]'));
  options.hidden = false;
  for (const [selector, original, field] of [
    ...['spin','strength','pinned'].map(k=>['[data-'+k+']',blobOptions.querySelector('[data-'+k+']'),k==='pinned'?'checked':'value']),
    ['[data-blob-size]', blobSize, 'value'], ['[data-blob-shape]', blobShape, 'value'],
    ['[data-blob-colour]', blobColour, 'checked'], ['[data-entity-kind]', entityKind, 'value'],
    ['[data-gelatin-fill]', gelatinFill, 'value'], ['[data-gelatin-size]', gelatinSize, 'value'],
  ]) {
    const input = options.querySelector(selector);
    input[field] = original[field];
    input.onchange = () => {
      original[field] = input[field];
      if (original === gelatinFill) gelatinFill.onchange();
      showEntityOptions(options, entityKind.value);
      showEntityOptions(blobOptions, entityKind.value);
    };
  }
  return options;
}
hose.init(saved.hose);
let mode = (simple.ON && !simple.MODES.includes(saved.mode)) ? 'drop' : (saved.mode === 'heat' && !HEAT_TOOL ? 'drop' : saved.mode ?? 'drop'), stroke = null, over = null, dirty = true;
const picked = { drop: 0, draw: 0, fall: 0, vessel: 0, spark: 0, erase: 0 };
let vesselShape = 0, vesselWallPx = 5;
const vesselRadiusPx = () => Math.max(14 * DENSITY, Math.min(60 * DENSITY, Math.round(16 * DENSITY + brushPx() * 1.15)));
const vesselWallWorldPx = () => Math.max(2, Math.round(vesselWallPx * DENSITY));
// The saved picks are names; they become ids once a scene's materials exist.
const savedPicks = { ...saved.picked };
// The weapons tool's gun, kept across restarts.
// The heat tool's direction (ADR 0048): 1 warms, -1 cools; 0 lights fire (ADR 0074).
let heatSign = saved.heat ?? 1;
const HEAT = [[1, 'warm', '#e0702a'], [-1, 'cool', '#3a6ee8'], [0, 'fire', '#f5b02a']];
// How hard warm and cool push (pixel-game-4#136): a heat flux into the surface, a hob (low), a hot-air gun (medium) or
// a torch (high), or an oxy-fuel torch (max). The fluxes are settings.toml's; the engine gives their shares of the high one and the default's index.
const LEVELS = ['low', 'medium', 'high', 'max'];
let heatLevel = LEVELS.includes(saved.heatLevel) ? LEVELS.indexOf(saved.heatLevel) : null;
const levelShare = (view) => { const l = view.tool_levels(); return l[heatLevel ?? l[4]]; };
// World pixels for the CPU path, canvas pixels (cx, cy, from the top left) for the GPU one.
const pointer = { x: 0, y: 0, cx: 0, cy: 0, down: false, erase: false, push: false, lx: 0, ly: 0, grab: false, rect: null, inside: false, shape: false };

function materialName(h, id) {
  const ptr = jp.jp_material_name(h, id);
  return new TextDecoder().decode(new Uint8Array(jp.memory.buffer, ptr, jp.jp_name_len()).slice());
}

// The mode's materials. The GPU path takes the thin liquids (ADR 0037) and the grains (ADR 0038), and draws solids
// as well; a solid drawn there is ground until bodies reach the GPU (ADR 0036). On the CPU path a dropped solid is a
// body drawn as a rectangle.
// Mercury, baked beans and liquid nitrogen (pixel-game-4#59, #91) are offered there as soon as the table has them;
// creamed corn and coffee (#204) are Twin Peaks' and have no places in the game's palette.
const GPU_LIQUIDS = ['water', 'brine', 'oil', 'crude', 'honey', 'tar', 'lava', 'sand', 'gravel', 'soil', 'loam', 'snow', 'ice', 'salt', 'turf', 'mercury', 'baked beans', 'liquid nitrogen', 'foam', 'bromine', 'clerici solution', 'galinstan', 'flour', 'molten glass', 'glass', 'oobleck', 'orange juice', 'creamed corn', 'coffee', 'engine oil', 'purple sea', 'steam', 'gunpowder', 'nitroglycerin', 'c4', 'thermite', 'jelly'];
// The palette, one run of tiles keyed 1 to 9 and 0, then shift and the same digits. A place keeps its material in
// every tool and path. Grains and liquids, and three solids that sit where they are drawn; the line on each is its
// tile's title, from data/materials.toml.
// NEW LIQUIDS (pixel-game-4#59): shift+8, shift+9 and shift+0 are mercury, baked beans and liquid nitrogen. Baked
// beans took oobleck's place (pixel-game-4#91); oobleck stays in the table as the shear-thickening test material. A place
// whose material the table lacks is left out, so they appear with no change here once #59 is merged. Fire and smoke
// get no places: they come from burning.
const PLACES = [
  ['water', 'runny; oil floats on it'], ['sand', 'pours into heaps'], ['oil', 'light, floats on water'],
  ['lava', '1150 C, crusts as it cools'],
  ['gunpowder', 'burns as a fuse; explodes when confined; wet will not light'],
  ['nitroglycerin', 'dense shock-sensitive liquid; explodes on impact or heat'],
  ['c4', 'mouldable putty; ignores fire & drops; trigger with Spark'],
  ['thermite', 'burns white-hot into molten slag; melts straight through steel'],
  ['gravel', 'coarse, steep heaps'], ['soil', 'loose earth, low heaps'],
  ['snow', 'light grains, steep'], ['honey', 'thick, slow to spread'], ['tar', 'barely moves when cold'],
  ['brine', 'salt water, sinks in water'],
  ['crude', 'dark, thick, floats'], ['ice', 'cold grains, melts to water'], ['salt', 'dissolves in water'],
  ['turf', 'green grains, holds together'], ['wood', 'solid, sits where drawn'], ['steel', 'solid, sits where drawn'],
  ['concrete', 'solid, sits where drawn'], ['mercury', 'liquid metal, the heaviest'],
  ['baked beans', 'tomato sauce, beans hold together'], ['liquid nitrogen', '-196 C, boils away'],
  ['foam', 'very light, sprays out and piles up'], ['bromine', 'red-brown, 3100 kg/m3'],
  ['clerici solution', 'amber, 4250 kg/m3, densest solution'], ['galinstan', 'liquid metal, 6440 kg/m3'], ['flour', 'fine cohesive corn starch, dry powder'],
  ['molten glass', '1800 C, glowing, very slow'], ['glass', 'pale green grains, melts at 1700 C'], ['oobleck', 'cornflour and water, runs slowly, stiffens when struck'],
  ['loam', 'dark, rich, soaks slowly'], ['orange juice', 'runs like water, stains what it soaks'],
  ['packed soil', 'fixed soil bed for planting'],
  ['jelly', 'thick at rest, flows more easily when stirred'],
];
// The list's short name and two facts for each place, the numbers from data/materials.toml. A place missing here
// shows its full name and its line from PLACES.
const FACTS = {
  water: ['water', '1000 kg/m³ · boils at 100 C'], sand: ['sand', '1600 kg/m³ · heaps at 33°'],
  oil: ['oil', '830 kg/m³ · floats on water'], lava: ['lava', '2700 kg/m³ · 1150 C, crusts'],
  gravel: ['gravel', '1800 kg/m³ · heaps at 40°'], soil: ['soil', '1300 kg/m³ · heaps at 30°'],
  snow: ['snow', '300 kg/m³ · melts at 0 C'], honey: ['honey', '1420 kg/m³ · 30 Pa s, 30000x water'],
  tar: ['tar', '1030 kg/m³ · 10⁵ Pa s, barely moves'], brine: ['brine', '1100 kg/m³ · sinks in water'],
  crude: ['crude', '900 kg/m³ · 0.5 Pa s, floats'], ice: ['ice', '917 kg/m³ · floats, melts at 0 C'],
  salt: ['salt', '1200 kg/m³ · dissolves in water'], turf: ['turf', '1150 kg/m³ · roots hold it'],
  wood: ['wood', '500 kg/m³ · solid, burns'], steel: ['steel', '7850 kg/m³ · solid'],
  concrete: ['concrete', '2400 kg/m³ · solid'], mercury: ['mercury', '13534 kg/m³ · steel floats on it'],
  'baked beans': ['beans', '1080 kg/m³ · beans in sauce'], 'liquid nitrogen': ['LN₂', '807 kg/m³ · boils at -196 C'],
  foam: ['foam', '100 kg/m³ · sprays, piles up'], bromine: ['bromine', '3103 kg/m³ · red-brown liquid'],
  'clerici solution': ['clerici', '4250 kg/m³ · densest solution'], galinstan: ['galinstan', '6440 kg/m³ · liquid metal'],
  flour: ['flour', '550 kg/m³ · cohesive powder'], 'molten glass': ['hot glass', '2350 kg/m³ · 1800 C, very slow'],
  glass: ['glass', '2500 kg/m³ · melts at 1700 C'], basalt: ['basalt', '2700 kg/m³ · heaps at 40°'], oobleck: ['oobleck', '1240 kg/m³ · stiffens when struck'],
  loam: ['loam', '1250 kg/m³ · heaps at 30°'], 'orange juice': ['juice', '998 kg/m³ · stains orange'],
  gunpowder: ['gunpowder', '1000 kg/m³ · fuse / confined blast'],
  nitroglycerin: ['nitro', '1600 kg/m³ · impact & heat HE'],
  c4: ['C4', '1650 kg/m³ · Spark-triggered putty'],
  thermite: ['thermite', '2200 kg/m³ · melts steel @ 2500 °C'],
};
// Twin Peaks (twinpeaks.js): its four places and starts replace the game's for the session.
if (twin.ON) { PLACES.splice(0, PLACES.length, ...twin.PLACES); Object.assign(FACTS, twin.FACTS); Object.assign(STARTS, twin.STARTS); }
const START_NAMES = twin.ON ? Object.keys(twin.STARTS) : Object.keys(STARTS);
// A palette button as a list row: the tile, then the short name over its facts. The full name stays the button's
// only text, for the tools and checks that pick a button by it.
function listRow(b, url, short, facts) {
  if (url) b.style.setProperty('--tile', `url(${url})`);
  const sw = document.createElement('span');
  sw.className = 'sw';
  const tx = document.createElement('span');
  tx.className = 'tx';
  tx.dataset.n = short;
  tx.dataset.f = facts;
  b.prepend(sw);
  b.append(tx);
}
// The palette at a world scale (pixel-game-4#218, docs/plans/scale.md). Every material is correct at every scale;
// a place leaves from the scale where what makes it itself is smaller than a pixel (a bean, turf's rooted top
// 10 cm) or where it only comes in containers (a pixel is 3.4 m3 at x100), and basalt, lava's rubble, joins at x100.
// At x1 the list is PLACES as it was.
const SCALE_DROPS = [
  [10, ['baked beans']],
  [100, ['honey', 'turf', 'mercury', 'liquid nitrogen', 'bromine', 'clerici solution', 'galinstan', 'flour', 'oobleck']],
  [1000, ['oil', 'crude', 'tar', 'brine', 'salt', 'wood', 'steel', 'foam', 'molten glass', 'glass']],
];
const SCALE_ADDS = [[100, [['basalt', 'cooled lava rubble, heaps at 40°']]]];
const places = () => {
  const gone = SCALE_DROPS.filter(([k]) => SCALE >= k).flatMap(([, n]) => n);
  return [...PLACES.map((p) => (gone.includes(p[0]) ? null : p)), ...SCALE_ADDS.filter(([k]) => SCALE >= k).flatMap(([, p]) => p)];
};
const slotOf = (name) => places().findIndex((p) => p?.[0] === name);
// Slots 0 to 9 are the digits, 10 to 19 shift and the digit, 20 to 29 alt and the digit.
const slotKey = (i) => `${i >= 20 ? '⌥' : i >= 10 ? '⇧' : ''}${(i + 1) % 10}`;
const KEYS = { drop: 'Q', draw: 'B', fall: 'V', spark: 'F', erase: 'E', heat: 'H', gun: 'X', blob: 'J' };
prefs.fix((t) => {
  const [kind, m, name] = t.split(':');
  if (kind === 'mode') return KEYS[m];
  if (m === 'gun') return '';
  // A palette key shows its digit only; the shift mark is the tile's own (data-shift).
  const i = slotOf(name);
  return i < 0 ? '' : String((i + 1) % 10);
});
// Every tool takes a solid: the GPU hose cannot pour one, so picking one there takes the pencil (choose).
function offered(h, id, gpuPath) {
  const name = materialName(h, id);
  if (['sandbox boundary', 'crate boards', 'barrel staves', 'gelatin membrane'].includes(name)) return false;
  return !gpuPath || GPU_LIQUIDS.includes(name) || jp.jp_material_family(h, id) === 0;
}
function materialId(h, name) {
  for (let id = 1; id <= jp.jp_material_count(h); id++) if (materialName(h, id) === name) return id;
  return 0;
}
function palette(h, gpuPath) {
  const box = $('palette');
  box.replaceChildren();
  $('picked').textContent = '';
  if (simple.ON) $('mat-title').textContent = (mode === 'draw' || mode === 'vessel') ? 'materials · solids' : 'materials';
  if ((mode === 'erase' || mode === 'spark') && !simple.ON) return;
  if (mode === 'heat') {
    for (const [sign, name, c] of HEAT) {
      const b = document.createElement('button');
      b.innerHTML = `<i style="background:${c}"></i>${name}`;
      b.onclick = () => { heatSign = sign; for (const x of box.children) if (!x.dataset.level) x.classList.toggle('on', x === b); };
      b.classList.toggle('on', sign === heatSign);
      box.append(b);
    }
    if (pane?.view) {
      const group = [];
      const l = pane.view.tool_levels();
      LEVELS.forEach((name, i) => {
        const b = document.createElement('button');
        b.innerHTML = `<i style="background:${['#7a5a3a', '#c8742a', '#ffb347', '#fff2c4'][i]}"></i>${name}`;
        b.title = `${name} heat: ${Math.round(l[i] * 100)} % of the oxy-fuel torch's flux`;
        b.dataset.level = i;
        b.onclick = () => { heatLevel = i; for (const x of group) x.classList.toggle('on', x === b); };
        b.classList.toggle('on', i === (heatLevel ?? l[4]));
        group.push(b);
        box.append(b);
      });
    }
    return;
  }
  if (mode === 'gun') return;
  if (mode === 'blob') { $('picked').textContent = 'Click in open space'; return; }
  material = picked[mode];
  const shown = places();
  const all = tiles(jp, shown.filter(Boolean).map(([n]) => materialId(h, n)).filter(Boolean));
  shown.forEach((p, i) => {
    if (!p) return;
    const [name, desc] = p;
    const id = materialId(h, name);
    // A place whose material the engine lacks is left out; the rest keep their keys.
    if (!id) return;
    // In simple mode, fixed draw and ring/vessel offer solid materials only, and the hose offers everything but them.
    if (simple.ON && (mode === 'draw' || mode === 'vessel') && jp.jp_material_family(h, id) !== 0) return;
    if (simple.ON && mode === 'drop' && jp.jp_material_family(h, id) === 0) return;
    // The tile is the material's own pixels; its name stays the button's text for the tools that pick by name.
    const b = document.createElement('button');
    const nm = document.createElement('span');
    nm.className = 'nm';
    nm.textContent = name;
    b.append(nm);
    b.dataset.slot = i;
    if (i >= 20) b.dataset.alt = '';
    else if (i >= 10) b.dataset.shift = '';
    const tile = all.get(id);
    const [short, facts] = FACTS[name] ?? [name, desc];
    listRow(b, tile?.toDataURL(), short, facts);
    materials.mark(b, name);
    const c = `#${jp.jp_material_colour(h, id).toString(16).padStart(6, '0')}`;
    b.title = `${name}: ${desc} (${slotKey(i)})`;
    b.disabled = !offered(h, id, gpuPath);
    b.onclick = () => {
      if (toolFor(mode, id) !== mode) { choose(mode, id); return; }
      material = picked[mode] = id; dirty = true; for (const x of box.children) x.classList.toggle('on', x === b);
      $('picked').textContent = twin.ON ? short : name;
      $('picked').style.color = c;
      showSize();
      if (!rebuilding) announce(id);
      showTemp();
      showWet();
      mobile.sync();
    };
    box.append(b);
    if (mode !== 'erase' && mode !== 'spark' && material === id && !b.disabled && toolFor(mode, id) === mode) quietly(b);
  });
  // Nothing kept for this tool: water for the hose/fall, the first solid for fixed draw. Erase & Spark pick none.
  if (mode === 'erase' || mode === 'spark') return;
  const fits = (b) => !b.disabled && toolFor(mode, materialId(h, b.textContent)) === mode;
  if (!box.querySelector('.on')) quietly([...box.children].find((b) => b.textContent === 'water' && fits(b)) ?? [...box.children].find(fits));
}
// The palette's own clicks while it is built are not picks, so they show no name card.
let rebuilding = false;
function quietly(b) { if (!b) return; rebuilding = true; try { b.click(); } finally { rebuilding = false; } }
// A pick's name card (namecard.js): the name the list shows in a mode that renames (Twin Peaks), else the row's.
function announce(id) {
  if (!pane || !id) return;
  const n = materialName(pane.h, id);
  namecard.show(twin.ON ? FACTS[n]?.[0] ?? n : n, document.querySelector('#panes > .pane .view'));
}

// The charge slider: grams of TNT equivalent for every grenade that carries one, from the engine's ends; kept
// across starts. Zero (its first step) is each gun's own.
const CHARGES_G = [5, 10, 20, 32, 50, 100, 200, 500, 1000, 2000];
let chargeKept = 0;
function chargeSlider(g) {
  const row = g.view.charge_row ? JSON.parse(g.view.charge_row()) : null;
  showSets(g);
  if (!row) return;
  // At a world scale k the ends are k^3 times (jp-play Play::at_scale), and the steps with them.
  const list = CHARGES_G.map((c) => c * SCALE ** 3).filter((c) => c >= row.min * 0.999 && c <= row.max * 1.001);
  const el = $('charge-g');
  if (!el.dataset.made) { slider(el); el.dataset.made = '1'; }
  const say = (c) => (c >= 1e9 ? `${+(c / 1e9).toPrecision(3)} kt` : c >= 1e6 ? `${+(c / 1e6).toPrecision(3)} t` : c >= 1000 ? `${+(c / 1000).toPrecision(3)} kg` : `${c} g`);
  if (!list.includes(chargeKept)) chargeKept = 0;
  const now = chargeKept || row.own;
  el.max = list.length - 1;
  el.value = Math.max(0, list.indexOf(now));
  $('charge-g-v').textContent = say(now);
  g.view.set_charge(chargeKept);
  el.oninput = () => {
    chargeKept = list[Number(el.value)];
    g.view.set_charge(chargeKept);
    $('charge-g-v').textContent = say(chargeKept);
  };
}

// The water-content bar (pixel-game-4#153): the saturation a poured or drawn grain of any row that holds pore water
// (sand, soil) spawns at; kept across starts. Shown under the hose and the pen while such a row is picked.
const WETNESS = [['dry', 0], ['damp', 0.3], ['wet', 0.7], ['saturated', 1]];
let wetKept = 0;
function wetSlider() {
  const el = $('wet-s');
  if (!el.dataset.made) { slider(el); el.dataset.made = '1'; el.max = WETNESS.length - 1; }
  el.value = wetKept;
  $('wet-s-v').textContent = WETNESS[wetKept][0];
  pane?.view?.set_wetness(WETNESS[wetKept][1]);
  el.oninput = () => { wetKept = Number(el.value); wetSlider(); };
}
function showWet() {
  $('wet-set').hidden = !(pane?.view && (mode === 'drop' || mode === 'draw' || mode === 'fall') && pane.view.holds_water(material));
}

// The spawn temperature bar (pixel-game-4#198): the temperature C a poured or drawn particle starts at, kept across
// materials and starts. Its steps are these, kept to what suits the picked material, with the material's own phase
// points added and marked; one set past its limit changes phase on arrival (water over its boiling point flashes to
// steam, lava under its solidus lands as rock).
const TEMPS_C = [-20, -5, 0, 20, 40, 80, 95, 200, 600, 1000, 1400];
let tempKept = null;
let tempStops = [];
function tempFor(m) {
  const edge = m.boil !== null ? m.boil + 150 : m.melt !== null ? m.melt + 300 : 600;
  const floor = m.melt !== null && m.melt > 100 ? 20 : m.lo;
  const stops = [{ c: null, say: `default ${Math.round(m.def)} °C` }];
  const at = new Map();
  for (const c of TEMPS_C) if (c >= floor && c <= Math.min(edge, m.hi)) at.set(c, { c, say: c === 20 ? '20 °C' : `${c} °C`, mark: false });
  const mark = (c, word) => {
    if (c === null || c < m.lo || c > m.hi) return;
    const e = at.get(c) ?? { c, say: `${c} °C`, mark: true };
    e.say = `${c} °C ${word}`;
    e.mark = true;
    at.set(c, e);
  };
  mark(m.melt, m.freezes ? 'freezes' : 'melts');
  mark(m.boil, 'boils');
  return stops.concat([...at.values()].sort((a, b) => a.c - b.c));
}
function tempSlider() {
  const el = $('temp-s');
  if (!el.dataset.made) { slider(el); el.dataset.made = '1'; el.oninput = () => { tempKept = tempStops[Number(el.value)].c; tempApply(); }; }
  const m = JSON.parse(pane.view.spawn_marks(material));
  tempStops = tempFor(m);
  let i = tempStops.findIndex((s) => s.c === tempKept);
  if (i < 0) { i = 0; tempKept = null; }
  el.max = tempStops.length - 1;
  el.marks = tempStops.flatMap((s, k) => (s.mark ? [k] : []));
  el.value = i;
  tempApply();
}
function tempApply() {
  const el = $('temp-s');
  const s = tempStops[Number(el.value)];
  // Before the bar is first built (a start on the CPU path, or in a tool without it) there are no stops: the rows' own.
  if (!s) { pane?.view?.set_spawn_temperature(NaN); return; }
  $('temp-s-v').textContent = s.c === null ? 'default' : s.say;
  $('temp-s-v').title = s.say;
  // Off the bar's tools the spawns are the rows' own.
  pane?.view?.set_spawn_temperature(!$('temp-set').hidden && s.c !== null ? s.c : NaN);
  mobile.sync();
}
function showTemp() {
  shapes.show(!simple.ON && mode === 'draw' && !!pane);
  $('temp-set').hidden = !(pane?.view && (mode === 'drop' || mode === 'draw' || mode === 'fall'));
  if (!$('temp-set').hidden) tempSlider(); else tempApply();
}
function stepTemp(d) {
  if ($('temp-set').hidden) return;
  const el = $('temp-s');
  el.value = Math.max(0, Math.min(tempStops.length - 1, Number(el.value) + d));
  tempKept = tempStops[Number(el.value)].c;
  tempApply();
}

// The shape tools' panel (shapes.js), under the temperature bar in draw mode.
shapes.init(jp, () => ({ pane, material, stroke, tempKept }), () => { dirty = true; });

// Which weapon settings show: the laser's two sliders while the driven host has its beam picked, the charge while it
// has a fused weapon picked (control.js's `weapon`).
function showSets(g) {
  const w = g && control.weapon();
  $('laser-set').hidden = !w || !g.laser || w.row !== 'laser';
  $('charge-set').hidden = !w || !w.fused;
}

// The laser's two sliders, power and diameter, in its steps; kept across starts.
let laserKept = null;
function laserSliders(g) {
  const L = g.laser;
  showSets(g);
  if (!L) return;
  if (laserKept) Object.assign(L, laserKept);
  const rows = [['laser-power', L.powers, 'power', watts], ['laser-width', L.diameters, 'diameter', (d) => `${d} mm`]];
  for (const [id, list, key, say] of rows) {
    const el = $(id);
    if (!el.dataset.made) { slider(el); el.dataset.made = '1'; }
    el.max = list.length - 1;
    el.value = list.indexOf(L[key]);
    $(`${id}-v`).textContent = say(L[key]);
    el.oninput = () => {
      L[key] = list[Number(el.value)];
      laserKept = { power: L.power, diameter: L.diameter };
      $(`${id}-v`).textContent = say(L[key]);
    };
  }
}

// A viewer from the scene list, or from a save file's bytes (ADR 0031). A save always runs on the CPU path.
async function start(bytes, playground) {
  gpuRun = 0; slow = 0; fastFor = 0;
  pauseSign.reset();
  // Ultra is nine times the particles of low: the CPU path would crawl, so it is offered on the GPU only.
  const ultra = $('res').querySelector('[data-value="3"]');
  ultra.disabled = path === 'cpu';
  ultra.title = path === 'cpu' ? 'ultra needs the GPU path' : '0.5 cm pixels, for high-end systems';
  if (path === 'cpu' && density === '3') setDensity('2');
  DENSITY = scene === '3' && !(bytes instanceof ArrayBuffer) ? Number(density) : 1;
  SCALE = scene === '3' && !(bytes instanceof ArrayBuffer) ? Number(scale) : 1; SIZE = PLAY_M * SCALE / DENSITY;
  const run = ++starting;
  if (pane?.view) workshop.install(null);
  pane?.view?.free();
  pane = null;
  jp.jp_reset();
  let h;
  if (bytes instanceof ArrayBuffer) {
    { const to = jp.jp_inbox(bytes.byteLength); new Uint8Array(jp.memory.buffer, to, bytes.byteLength).set(new Uint8Array(bytes)); }
    h = jp.jp_load();
    if (h === 0xffffffff) {
      const msg = new TextDecoder().decode(new Uint8Array(jp.memory.buffer, jp.jp_error(), jp.jp_error_len()).slice());
      $('status').textContent = $('notice').textContent = `load failed: ${msg}`;
      bytes = null;
    } else {
      scene = String(jp.jp_scene(h));
    }
  }
  // Fit a fresh Workshop to the playable rectangle, including safe areas.
  // Loaded worlds retain their authored dimensions.
  const room = [null, null];
  const framed = front.ON || (simple.ON && !!playground && playground !== '@workshop');
  document.body.classList.toggle('framed', framed);
  if (framed) {
    room[0] = $('panes').clientWidth;
    room[1] = $('panes').clientHeight;
  }
  if (simple.ON && phone.on && playground === '@workshop') {
    const [width, height] = simple.viewport();
    const strips = document.createElement('div');
    strips.style.cssText = 'position:fixed;visibility:hidden;height:calc(var(--play-top) + var(--play-bottom))';
    document.body.append(strips);
    room[0] = width;
    room[1] = height - strips.offsetHeight;
    strips.remove();
  }
  // Half the box in the light version, and without WebGPU unless Full is asked for (docs/design/light-version.md).
  const sandboxBox = simple.ON && scene === '3' && !(bytes instanceof ArrayBuffer) && !replaying && jp.jp_create_sandbox
    ? simple.sandboxSize(...room, (phone.on ? 48000 : 400 * 220) / (front.ON && (grade.light() || (path === 'cpu' && !grade.wantsFull)) ? 2 : 1))
    : null;
  const makeSim = () => (sandboxBox
    ? jp.jp_create_sandbox(sandboxBox[0], sandboxBox[1], SIZE, PLAY_M * SCALE)
    : jp.jp_create_scaled(Number(scene), SIZE, PLAY_M * SCALE));
  if (!(bytes instanceof ArrayBuffer)) h = makeSim();
  document.querySelector('#panes > .pane')?.remove();
  const w = jp.jp_width(h), ht = jp.jp_height(h);
  // The margin's source (margin.js): the scene as built, in a sim of its own run one tick, since the walls and the
  // floor are the first tick's commands, then dropped. A save is its own.
  const bare = bytes instanceof ArrayBuffer || !jp.jp_forget ? h : makeSim();
  if (bare !== h) jp.jp_step(bare);
  const frame0 = jp.jp_render(bare);
  margin.source(new Uint8ClampedArray(jp.memory.buffer, frame0, w * ht * 4), w, ht, DENSITY);
  if (bare !== h) jp.jp_forget(bare);
  jp.jp_render(h);
  let zoom = 1;
  const div = document.createElement('div');
  div.className = 'pane';
  const label = $('label');
  let canvas = document.createElement('canvas');
  canvas.width = w; canvas.height = ht;
  // The overlay shows the brush and the stroke being drawn, at view pixels over the scene.
  const holder = document.createElement('div');
  holder.className = 'view';
  over = document.createElement('canvas');
  over.className = 'over';
  over.width = w; over.height = ht;
  holder.append(canvas, over);
  div.append(holder);
  if (METRICS) div.append(metrics.canvas, metrics.line);
  $('panes').prepend(div);
  // On the GPU path the canvas is the surface, at device pixels: the solver letterboxes the world into it.
  let view = null, adapter = '';
  // On phones in simple mode, dpr=1 cuts fragment/compositor bandwidth 2.25x while keeping >2 screen px per sim cell.
  const dpr = simple.ON && phone.on ? 1 : Math.min(2, window.devicePixelRatio || 1);
  const surface = () => {
    // Following scales the composited scene. Resizing must not also scale the GPU target.
    const r = workshop.following() ? {width:parseFloat(canvas.style.width),height:parseFloat(canvas.style.height)} : canvas.getBoundingClientRect();
    let sw = Math.round(r.width * dpr), sh = Math.round(r.height * dpr);
    const lim = 4096;
    if (simple.ON && Math.max(sw, sh) > lim) { const k = lim / Math.max(sw, sh); sw = Math.round(sw * k); sh = Math.round(sh * k); }
    return [Math.max(1, sw), Math.max(1, sh)];
  };
  if (path === 'webgpu' && !METRICS && !(bytes instanceof ArrayBuffer)) {
    canvas.style.width = `${w}px`; canvas.style.height = `${ht}px`;
    try {
      ({ view, name: adapter } = await gpu.open(canvas, Number(scene), SIZE, DENSITY, sandboxBox));
      if (run === starting) gpuWhy = '';
    } catch (e) {
      crash.report('gpu_open_fail', { why: e.message, density: DENSITY });
      if (run === starting && DENSITY === 3) { ultraFailed(e.message.split('\n')[0]); start(); return; }
      if (run === starting) gpuWhy = e.message.split('\n')[0];
      // The box was made for the graphics chip: without it the page takes a smaller one.
      if (run === starting && front.ON) { path = 'cpu'; start(); return; }
      // A canvas holds one kind of context for good; the CPU path draws on a fresh one.
      const fresh = document.createElement('canvas');
      fresh.width = w; fresh.height = ht;
      canvas.replaceWith(fresh);
      canvas = fresh;
    }
    if (run !== starting) { view?.free(); return; }
  } else if (path === 'webgpu') {
    gpuWhy = METRICS ? 'metrics record on the CPU path' : 'a save loads on the CPU path';
  }
  // A replay feeds the recorded calls to the bare view, its surface size among them; otherwise every call is logged.
  const replay = view && replaying ? new Replay(replaying, replaying.meta.to) : null;
  if (replay) view.game_world(w, ht);
  if (!replay) view = session.begin(view, canvas, { scene: Number(scene), start: $('start').value, path: view ? 'webgpu' : 'cpu', adapter, size_m: SIZE, scale: SCALE, dpr, physics: jp.jp_physics_version(), build, agent: navigator.userAgent });
  canvas.ondragover = (e) => e.preventDefault();
  canvas.ondrop = (e) => { e.preventDefault(); e.dataTransfer.files[0]?.arrayBuffer().then(start); };
  // The largest size that fits the whole window both ways (pixel-game-4#231), the panels floating over it: whole
  // device pixels per world pixel when that keeps 88 % of the room, else the room itself. The margin left over is the
  // scene's own ground and air, drawn by margin.js.
  let needPresent = true;
  let openWalls = false;
  const [initW, initH] = simple.viewport();
  const initPortrait = initH > initW;
  let lastSurf = [0, 0];
  const fit = () => {
    const [vw, vh] = simple.ON ? simple.viewport() : [window.innerWidth, window.innerHeight];
    // If a phone flips portrait <-> landscape while the sandbox is empty, rebuild to the new native aspect.
    if (front.ON && phone.on && (vh > vw) !== initPortrait && !front.touched()) { start(null); return; }
    if (!playground && sandboxBox && phone.on && (vh > vw) !== initPortrait && (!view || view.particles() === 0)) {
      start();
      return;
    }
    needPresent = true;
    if (framed || document.body.classList.contains('play-controls')) {
      zoom = Math.min($('panes').clientWidth / w, $('panes').clientHeight / ht);
    } else if (simple.ON) {
      zoom = Math.max(vw / w, vh / ht);
    } else {
      const most = Math.max(0.25, Math.min(vw / w, vh / ht));
      const whole = Math.floor(most * dpr * DENSITY) / (dpr * DENSITY);
      zoom = whole >= 0.88 * most ? whole : Math.floor(most * w * dpr) / (w * dpr);
      // A phone fills the screen at whatever scale fits, whole pixels or not.
      if (phone.on) zoom = Math.min($('panes').clientWidth / w, $('panes').clientHeight / ht);
    }
    canvas.style.width = `${w * zoom}px`; canvas.style.height = `${ht * zoom}px`;
    over.style.width = canvas.style.width; over.style.height = canvas.style.height;
    for (const l of holder.querySelectorAll('.gunlay')) { l.style.width = canvas.style.width; l.style.height = canvas.style.height; }
    if (METRICS) metrics.canvas.width = w * zoom;
    if (view && !replay) {
      const [sw, sh] = surface();
      if (sw !== lastSurf[0] || sh !== lastSurf[1]) {
        lastSurf = [sw, sh];
        canvas.width = sw;
        canvas.height = sh;
        view.resize(sw, sh);
      }
    }
    margin.paint(canvas, simple.ON || phone.on || openWalls);
  };
  fit();
  let resizeTimer = 0;
  window.onresize = () => {
    if (!simple.ON || !phone.on) { fit(); return; }
    clearTimeout(resizeTimer);
    resizeTimer = setTimeout(fit, 120);
  };
  const scr = screen(canvas, w, ht, jp.jp_view_x0(h), jp.jp_view_y0(h));
  pointer.sampled=false;
  const at = (e) => {
    pointer.sampled=true;
    pointer.clientX=e.clientX;
    pointer.clientY=e.clientY;
    pointer.touch=e.pointerType==='touch';
    Object.assign(pointer,scr.toWorld(e.clientX,e.clientY));
  };
  canvas.oncontextmenu = (e) => e.preventDefault();
  // The wheel steps the brush through its sizes: up larger, down smaller. A trackpad sends many small events a swipe,
  // so the travel is summed and a size taken each WHEEL_STEP_PX; a mouse's line clicks step one each.
  canvas.addEventListener('wheel', (e) => {
    e.preventDefault();
    if (front.ON) { front.wheel(e); dirty = true; return; }
    wheel = e.deltaMode === 0 ? wheel + e.deltaY : Math.sign(e.deltaY) * WHEEL_STEP_PX;
    const n = Math.trunc(wheel / WHEEL_STEP_PX);
    if (!n) return;
    wheel -= n * WHEEL_STEP_PX;
    const s = $('brush');
    s.selectedIndex = Math.max(0, Math.min(hose.top(s), s.selectedIndex - n));
    showSize(); dirty = true;
  }, { passive: false });
  // In drop mode on the CPU path, pressed on a body the pointer is a hand, and with a solid it draws a body's
  // rectangle. In draw mode the stroke grows until the release, and then becomes its material.
  // A press at client (e.clientX, e.clientY), from the pointer or a controller (gamepad.js).
  const press = (e, erase, push) => {
    at(e);
    if (mode === 'blob' && view && !replay && !erase && !push) {
      const x = pointer.x + 0.5, y = pointer.y + 0.5;
      const kind = entityKind.value;
      let id;
      if (workshop.place(kind,x,y,materialId(h,'wood'))) { needPresent = dirty = true; return; }
      if (kind === 'gelatin') id = view.spawn_gelatin_sized(x, y, materialId(h, gelatinFill.value), Number(gelatinSize.value));
      else if (kind === 'blob') id = view.spawn_blob_shape(x, y, Number(blobSize.value), Number(blobColour.checked), Number(blobShape.value), enabled('pressure') ? Number(blobPressure.value) / 100 : undefined);
      else id = view.spawn_prop(kind === 'crate' ? 0 : 1, x, y);
      $('picked').textContent = id == null ? 'Needs open space' : 'Click in open space';
      // A body is only drawn once a tick has taken it in.
      if (front.ON && paused && id != null) view.tick_held();
      needPresent = true;
      return id != null;
    }
    pointer.down = true; pointer.erase = erase; pointer.push = push;
    pointer.lx = pointer.x; pointer.ly = pointer.y;
    pointer.shape = !simple.ON && mode === 'draw' && !erase && !push && shapes.down(pointer.x, pointer.y);
    if (view || mode !== 'drop') return;
    pointer.grab = !pointer.erase && jp.jp_grab(h, pointer.x, pointer.y) === 1;
    const solid = jp.jp_material_family(h, material) === 0;
    pointer.rect = !pointer.erase && !pointer.grab && solid ? [pointer.x, pointer.y] : null;
  };
  canvas.onpointerdown = (e) => {
    if (front.ON) { front.down(e); return; }
    if (!e.isPrimary && workshop.isPlaying() && e.pointerType==='touch') {
      const p=scr.toWorld(e.clientX,e.clientY);
      workshop.takePointer(e,p.x,p.y,mode,entityKind.value);
      if(workshop.ownsPointer(e.pointerId))at(e);
      return;
    }
    if (!e.isPrimary) { stroke?.clear(); pointer.down = false; pointer.erase = false; dirty = true; return; }
    if (e.button === 2) { radial(e.clientX, e.clientY, h); return; }
    if (view && !replay && e.button === 0) {
      at(e);
      if (workshop.takePointer(e,pointer.x,pointer.y,mode,entityKind.value)) return;
    }
    // The turret tool puts a gun on what is under the pointer, facing the box's middle, and the player takes it.
    if (mode === 'gun' && view && !replay && e.button === 0) { at(e); placeTurret(pointer.x, pointer.y); return; }
    // The ring / vessel tool stamps a fixed-ground hollow Ring, Box, or Cup that cracks under overpressure.
    if (mode === 'vessel' && view && !replay && e.button === 0) {
      at(e);
      const solidMat = jp.jp_material_family(h, material) === 0 ? material : (materialId(h, 'concrete') || materialId(h, 'steel') || material);
      view.paint_vessel(vesselShape, solidMat, pointer.cx, pointer.cy, vesselRadiusPx(), vesselWallWorldPx());
      needPresent = true;
      dirty = true;
      return;
    }
    canvas.setPointerCapture(e.pointerId);
    press(e, mode === 'erase' || e.shiftKey || phone.erasing(), e.altKey);
    if (mode === 'spark' && view && !replay && !paused && !pointer.push && !pointer.erase) {
      pane.sparkPress = [pointer.cx, pointer.cy];
    }
  };
  canvas.onpointermove = (e) => {
    if (front.ON) { front.move(e); return; }
    if (!e.isPrimary && !workshop.ownsPointer(e.pointerId)) return;
    at(e); dirty = true; if (mode === 'draw') shapes.move([pointer.x, pointer.y]); };
  canvas.onpointerenter = () => { pointer.inside = true; dirty = true; };
  canvas.onpointerleave = () => { front.leave(); pointer.inside = false; dirty = true; shapes.move(null); };
  canvas.ondblclick = () => shapes.dbl();
  const release = () => {
    if (!pointer.down) return;
    if (pointer.shape) { shapes.up(pointer.x, pointer.y); pointer.down = false; pointer.shape = false; dirty = true; return; }
    if (pointer.grab) jp.jp_release(h);
    if (pointer.rect) {
      const [x0, y0, x1, y1] = box();
      jp.jp_body(h, material, x0, y0, x1, y1);
    }
    // A stroke in draw mode stays fixed in place; in fall mode it spawns as a falling body (solids) or loose particles.
    if (stroke.any) {
      needPresent = true;
      if (front.ON && view) {
        front.drawn(stroke.take(), material, mode === 'fall', (x0, y0, x1, y1) => view.paint(material, x0, y0, x1, y1));
      } else if (mode === 'fall') {
        const m = stroke.take();
        if (m) {
          const tc = tempKept ?? NaN;
          if (view) view.shape(material, m.x0, m.y0, m.w, m.h, m.mask, 0, 0, tc, tc, false);
          else {
            { const to = jp.jp_inbox(m.mask.length); new Uint8Array(jp.memory.buffer, to, m.mask.length).set(m.mask); }
            jp.jp_shape(h, material, m.x0, m.y0, m.w, m.h, 0, 0, tc, tc, 0);
          }
        }
      } else {
        stroke.commit((x0, y0, x1, y1) => view ? view.paint(material, x0, y0, x1, y1) : jp.jp_fill(h, material, x0, y0, x1, y1));
      }
      dirty = true;
    }
    pointer.down = false; pointer.grab = false; pointer.rect = null; pointer.erase = false; dirty = true;
  };
  canvas.onpointerup = (e) => { if (front.ON) front.up(e); else release(); };
  const cancel = () => { stroke?.clear(); pointer.down = false; pointer.grab = false; pointer.rect = null; pointer.erase = false; dirty = true; };
  canvas.onpointercancel = (e) => { if (front.ON) front.up(e, true); else cancel(); };
  // The sun (ADR 0076) unless ?light=0.
  if (LIGHT_OFF) { if (view) view.set_lighting(false); else jp.jp_light(h, 0); }
  if (view) view.set_smoothing(smooth.on && !grade.plain());
  if (view && smooth.on && !grade.plain() && AA >= 0) view.set_smoothing_rule(AA);
  smooth.disabled = !view;
  if (view) view.set_tonemap(hdr.on ? TONEMAP : 0);
  hdr.disabled = !view;
  // The weapons ride the live view; a replay and the CPU path have none.
  const guns = view && !replay ? new Guns(view, holder, w, ht, jp.jp_view_x0(h), jp.jp_view_y0(h), PLAY_M * SCALE) : null;
  if (guns) globalThis.jpGuns = guns;
  if (guns) { guns.canvas.style.width = canvas.style.width; guns.canvas.style.height = canvas.style.height; laserSliders(guns); chargeSlider(guns); }
  pane = { h, w, ht, label, view, guns, adapter, canvas, replay, cancel, ctx: view ? null : canvas.getContext('2d'), t: 0, ms: 0, at, press, release, openWalls: () => { openWalls = true; margin.paint(canvas, true); needPresent = true; }, presentNow: () => { needPresent = true; }, needPresent: () => { const v = needPresent; needPresent = false; return v; } };
  workshop.install(replay ? null : view, canvas, w, ht, jp.jp_view_x0(h), jp.jp_view_y0(h), DENSITY, fit);
  const liquidNames = view ? Array.from(view.gelatin_liquids(), id => materialName(h, id)).sort() : [];
  gelatinFill.replaceChildren(...liquidNames.map(name => new Option(name, name)));
  gelatinFill.value = liquidNames.includes(gelatinLiquid) ? gelatinLiquid : 'jelly';
  wetSlider();
  showWet();
  showTemp();
  // The CPU has no heat (ADR 0074), so its temperature map would be flat grey; pressure works on both paths.
  maps.temp.disabled = !view;
  if (!view && maps.temp.on) maps.temp.on = false;
  if (maps.temp.on && maps.pressure.on) maps.pressure.on = false;
  settle.attach(view);
  mapOverlay();
  metrics.n = 0;
  stroke = new Stroke(jp.jp_view_x0(h), jp.jp_view_y0(h), w, ht);
  dirty = true;
  for (const [m, n] of Object.entries(savedPicks)) { const id = materialId(h, n); if (id) picked[m] = id; delete savedPicks[m]; }
  setMode(mode);
  $('save').disabled = !!view;
  $('res').hidden = scene !== '3';
  $('scl').hidden = scene !== '3';
  if (playground && view) {
    const preset = PLAYGROUNDS.find(p => p.id === playground);
    backdrop.choose(preset.sky);
    bkd.show(backdrop.current());
    if (preset.material) choose('drop', materialId(h, preset.material));
    layPlayground(playground, view, w, ht, 4 * DENSITY);
    if (playground === '@workshop' && view.runner_state().length) workshop.setPlaying(true);
  } else if (scene === '3' && !(bytes instanceof ArrayBuffer) && !replay) {
    apply($('start').value, (n) => materialId(h, n),
      (m, x0, y0, x1, y1) => view ? view.paint(m, x0, y0, x1, y1) : jp.jp_fill(h, m, x0, y0, x1, y1),
      (m, x0, y0, bw, bh) => view ? view.body(m, x0, y0, bw, bh, new Uint8Array(bw * bh).fill(1)) : jp.jp_body(h, m, x0, y0, x0 + bw, y0 + bh), DENSITY,
      (x, y, f, kind, name) => view && (kind === 'machine' ? machines.place(view, x, y, f, name) : kind === 'turret' ? control.turret(view, x, y, f) : control.tank(view, x, y, f)),
      (m, x0, y0, bw, bh, stroke, period) => view && view.paddle(m, x0, y0, bw, bh, stroke, period),
      (n) => view ? view.layout(n) : jp.jp_layout(h, LAYOUTS.indexOf(n)));
  }
  if (view && !replay) characters.started();
  owed = 0; simSpent = 0; realSpent = 0; behindFor = 0;
  const bkdOn = backdrop.attach(canvas, view, w / DENSITY, ht / DENSITY, PLAY_M * SCALE);
  $('bkd').hidden = !bkdOn;
  setups.syncVisibility(!!view);
  if (!view) draw();
  margin.paint(canvas, simple.ON || phone.on || openWalls);
  front.started(playground);
}
// The controller's side (gamepad.js): what it can do in the viewer, each as the mouse or a key would.
const blobAvailable = () => !!pane?.view?.entities_supported() && !pane.replay;
const TOOLS = () => [
  ...(simple.ON ? ['drop', 'draw', 'fall', 'erase'] : ['drop', 'draw', 'erase', ...(HEAT_TOOL ? ['heat'] : []), ...(pane?.guns ? ['gun'] : [])]),
  ...(blobAvailable() ? ['blob'] : []),
];
// A turret at world pixel (x, y), facing the middle of the box, driven at once (the 'gun' mode is the turret tool).
function placeTurret(x, y) {
  const p = pane;
  if (!p?.view || p.replay) return;
  const mid = jp.jp_view_x0(p.h) + p.w / 2;
  control.turret(p.view, x, y, x < mid ? 1 : -1, true);
}
let beforeErase = 'drop';
const pad = {
  connected(id) {
    $('pad-now').textContent = id ? `connected: ${id}` : 'none connected';
    if (!id) { pointer.inside = false; dirty = true; menu.close(); rings.close(); }
  },
  modal: () => !$('ask').hidden ? 'ask' : modal.isModalOpen() ? 'modal' : menu.state().open ? 'menu' : null,
  answer: (ok) => { if (!$('ask').hidden) $(ok || $('ask-no').hidden ? 'ask-yes' : 'ask-no').click(); else modal.answerModal(ok); },
  box: () => simple.visibleBox(pane?.canvas),
  point(x, y) { pane.at({ clientX: x, clientY: y }); pad.show(x, y); },
  show(x, y) { if (!pointer.inside) { pointer.inside = true; dirty = true; } cursor.moveTo(x, y); },
  aim(rad) { hose.point(rad); dirty = true; },
  pressure(d) { hose.press(d); dirty = true; },
  press(x, y, erase) {
    if (mode === 'gun' && !erase) { pane.at({ clientX: x, clientY: y }); placeTurret(pointer.x, pointer.y); return; }
    pane.press({ clientX: x, clientY: y }, erase || mode === 'erase', false);
  },
  release: () => pane?.release(),
  size(d) {
    const s = $('brush');
    s.selectedIndex = Math.max(0, Math.min(hose.top(s), s.selectedIndex + d));
    showSize(); dirty = true;
  },
  // The wheel holds the palette's places, so erase goes back to the tool before it to offer them.
  wheel(open, x, y) {
    if (!open) { rings.take(); return false; }
    if (mode === 'erase') setMode(beforeErase);
    return rings.open(x, y, [...$('palette').children]);
  },
  steer: (dx, dy) => rings.steer(dx, dy),
  nudge: (along, out) => rings.nudge(along, out),
  cycle() { if (mode !== 'erase') beforeErase = mode; const t = TOOLS(); setMode(t[(t.indexOf(mode) + 1) % t.length]); },
  erase() { if (mode === 'erase') setMode(beforeErase); else { beforeErase = mode; setMode('erase'); } },
  pause: () => $('pause').click(),
  menu(what, d) { if (what === 'open') menu.open('menu', menuRows()); else menu[what](d); },
};
// Start's menu: what the top bar does, and the settings behind it.
function menuRows() {
  const names = START_NAMES;
  let next = $('start').value;
  const shown = DENSITIES.filter((d) => !$('res').querySelector(`[data-value="${d}"]`).disabled);
  let q = density;
  const qName = (d) => $('res').querySelector(`[data-value="${d}"] .nm`).textContent;
  const on = (t) => (t.on ? 'on' : 'off');
  const bkdList = BACKDROPS;
  const settings = [
    ...($('res').hidden ? [] : [{ label: 'quality', value: () => qName(q), side: (d) => { q = shown[(shown.indexOf(q) + d + shown.length) % shown.length]; }, pick: () => pickDensity(q) }]),
    ...(simple.ON || smooth.disabled ? [] : [{ label: 'smooth edges', value: () => on(smooth), pick: () => { smooth.flip(); return true; } }]),
    ...(simple.ON || hdr.disabled ? [] : [{ label: 'hdr', value: () => on(hdr), pick: () => { hdr.flip(); return true; } }]),
    ...(simple.ON || maps.temp.disabled ? [] : [{ label: 'temperature map', value: () => on(maps.temp), pick: () => { maps.temp.flip(); return true; } }]),
    ...(simple.ON || maps.pressure.hidden ? [] : [{ label: 'pressure map', value: () => on(maps.pressure), pick: () => { maps.pressure.flip(); return true; } }]),
    ...($('bkd').hidden ? [] : [{ label: 'backdrop', value: () => backdrop.current(), side: (d) => pickBackdrop(bkdList[(bkdList.indexOf(backdrop.current()) + d + bkdList.length) % bkdList.length]), pick: () => true }]),
    { label: 'info', value: () => ($('info').hidden ? 'off' : 'on'), pick: () => { $('info-btn').click(); return true; } },
  ];
  return [
    { label: 'continue' },
    { label: () => (paused ? 'resume' : 'pause'), pick: () => { $('pause').click(); return true; } },
    { label: 'restart', pick: () => ask('This will restart the simulation. Are you sure?', 'restart', () => start()) },
    { label: 'start again', pick: () => ask('This reloads the page and starts again from nothing.', 'reload', () => location.reload()) },
    ...(simple.ON ? [] : [{ label: 'scenario', value: () => next, side: (d) => { next = names[(names.indexOf(next) + d + names.length) % names.length]; }, pick: () => pickStart(next) }]),
    { label: 'settings', rows: settings },
  ];
}
// From the console or a probe: jpDebug.lose() destroys the GPU device, as a driver reset would.
globalThis.jpDebug = { scale: () => Number(scale), askMotion: () => pane?.view?.request_print(), motion: () => pane?.view?.take_motion(), lose: () => pane?.view?.lose(), view: () => pane?.view, settle: () => settle.reading(pane?.view), pause: () => pauseSign.state(), radial: () => layeredRadialState(), mobile: () => mobile.state(), setups: setups.api(),
  // The CPU wasm and the running viewer's handle, for the checks that build sims of their own (tools/materials-check.mjs).
  cpu: () => ({ jp, h: pane?.h }),
  // What the controller has done, for the checks (tools/pad-check.mjs).
  pad: () => ({ ...gamepad.state(), wheel: rings.state(), menu: menu.state(), padMode: document.body.classList.contains('pad'), mode, material: pane && material ? materialName(pane.h, material) : '', brush: $('brush').value, aim: hose.aimRad(), level: hose.level(), paused, pointer: { ...pointer } }) };

// The right button's menu at the pointer: in simple mode a 3-layer concentric ring wheel, else the full radial.
function radial(x, y, h) {
  const gpuPath = !!pane?.view;
  if (simple.ON) {
    const shown = places();
    const all = tiles(jp, shown.filter(Boolean).map(([n]) => materialId(h, n)).filter(Boolean));
    const tiers = [[], [], []];
    shown.forEach((p, i) => {
      if (!p) return;
      const [name] = p;
      const id = materialId(h, name);
      if (!id || !offered(h, id, gpuPath)) return;
      const tier = Math.min(2, Math.floor(i / 10));
      const [short] = FACTS[name] ?? [name];
      const colour = `#${jp.jp_material_colour(h, id).toString(16).padStart(6, '0')}`;
      const tileUrl = all.get(id)?.toDataURL() ?? '';
      const solid = jp.jp_material_family(h, id) === 0;
      tiers[tier].push({ id, name, short, colour, tileUrl, solid });
    });
    const tools = [
      { mode: 'drop', label: 'hose', colour: '#5cc8ff' },
      { mode: 'draw', label: 'fixed', colour: '#ffd23f' },
      { mode: 'fall', label: 'fall', colour: '#7be382' },
      { mode: 'erase', label: 'erase', colour: '#ff7fa8' },
    ];
    openLayeredRadial(x, y, tiers, tools, { mode, material }, (id) => choose(mode, id), (m) => setMode(m));
    return;
  }
  const items = (m) => {
    const list = [];
    if (m === 'heat') return HEAT;
    for (let id = 1; m !== 'erase' && id <= jp.jp_material_count(h); id++) {
      const n = materialName(h, id);
      if (offered(h, id, gpuPath) && (!twin.ON || twin.allows(n))) list.push([id, n, `#${jp.jp_material_colour(h, id).toString(16).padStart(6, '0')}`, twin.ON ? FACTS[n]?.[0] : undefined]);
    }
    return twin.ON ? list.sort((a, b) => slotOf(a[1]) - slotOf(b[1])) : list;
  };
  const modes = [['drop', gpuPath ? 'hose' : 'drop'], ['draw', 'draw'], ['erase', 'erase']];
  if (HEAT_TOOL) modes.push(['heat', 'heat']);
  openRadial(x, y, modes, items,
    choose, [mode, mode === 'heat' ? heatSign : material]);
}

// The tool follows the material (pixel-game-4#86): a solid takes the pen on the GPU path, where the hose can't pour one,
// and anything that isn't a solid picked with the pen goes back to the hose.
function toolFor(m, id) {
  if (!pane) return m;
  const solid = jp.jp_material_family(pane.h, id) === 0;
  if (m === 'vessel') return solid ? 'vessel' : 'drop';
  if (simple.ON) {
    if (m === 'fall') return 'fall';
    if (m === 'drop' || m === 'draw' || m === 'erase' || m === 'spark' || m === 'blob') return solid ? 'draw' : 'drop';
    return m;
  }
  if (m !== 'drop' && m !== 'draw') return m;
  // The shape tools (shapes.js) take any row; the pen hands a liquid or a grain to the hose.
  return m === 'drop' && solid && pane.view ? 'draw' : m === 'draw' && !solid && !shapes.takes() ? 'drop' : m;
}
function choose(m, id) {
  if (m !== 'heat') m = toolFor(m, id);
  if (m === 'heat') heatSign = id; else picked[m] = id;
  setMode(m);
  if (m === 'drop' || m === 'draw' || m === 'fall' || m === 'vessel') announce(id);
}

// A hotkey's target (prefs.js) taken as a click on it would.
function activate(t) {
  const [kind, m, name] = t.split(':');
  if (kind === 'mode') { if (m !== 'heat' || HEAT_TOOL) setMode(m); return; }
  if (m === 'heat') { if (!HEAT_TOOL) return; const sign = HEAT.find((x) => x[1] === name)?.[0]; if (sign !== undefined) choose(m, sign); return; }
  const id = pane ? materialId(pane.h, name) : 0;
  if (id && offered(pane.h, id, !!pane.view)) choose(m, id);
}

// The mode's buttons and palette; the keys' hose rows dim away from the hose.
// Each tool keeps its own size (pixel-game-4#82): the brush select holds the current tool's, swapped on a change.
const toolSize = { ...saved.sizes };
function setMode(m) {
  workshop.setPlaying(false);
  if (simple.ON && !simple.MODES.includes(m)) m = 'drop';
  if (!simple.ON && m === 'fall') m = 'draw';
  if (m === 'heat' && !HEAT_TOOL) m = 'drop';
  if (m === 'gun' && !pane?.guns) m = 'drop';
  const canBlob = blobAvailable();
  if (m === 'blob' && !canBlob) m = 'drop';
  if (mode) toolSize[mode] = $('brush').value;
  mode = m;
  if (toolSize[m] && [...$('brush').options].some((o) => o.value === toolSize[m])) $('brush').value = toolSize[m];
  $('m-drop').classList.toggle('on', m === 'drop');
  $('m-drop').title = pane && !pane.view ? 'pour (Q)' : 'hose (Q)';
  $('m-draw').classList.toggle('on', m === 'draw');
  $('m-fall').hidden = !simple.ON;
  $('m-fall').classList.toggle('on', m === 'fall');
  $('m-vessel').hidden = !pane?.view;
  $('m-vessel').classList.toggle('on', m === 'vessel');
  $('vessel-set').hidden = !pane?.view || m !== 'vessel';
  if (m === 'vessel' && pane && (!picked.vessel || jp.jp_material_family(pane.h, picked.vessel) !== 0)) {
    picked.vessel = materialId(pane.h, 'concrete') || materialId(pane.h, 'steel') || picked.draw;
  }
  $('m-spark').hidden = !pane?.view;
  $('m-spark').classList.toggle('on', m === 'spark');
  $('m-erase').classList.toggle('on', m === 'erase');
  $('m-heat').classList.toggle('on', m === 'heat');
  $('m-heat').hidden = simple.ON || !HEAT_TOOL;
  $('m-gun').hidden = simple.ON || !pane?.guns;
  $('m-blob').hidden = !canBlob;
  $('m-blob').classList.toggle('on', m === 'blob');
  blobOptions.hidden = m !== 'blob';
  $('m-gun').classList.toggle('on', m === 'gun');
  $('gun-keys').hidden = simple.ON || m !== 'gun';
  if (pane?.guns) showSets(pane.guns); else { $('laser-set').hidden = true; $('charge-set').hidden = true; }
  $('keys').style.display = m === 'gun' || m === 'blob' ? 'none' : '';
  $('size').parentElement.style.display = m === 'gun' || m === 'blob' ? 'none' : '';
  for (const e of document.querySelectorAll('#keys .pad, #keys .hose-only')) e.classList.toggle('off', !(m === 'drop' && pane?.view));
  if (pane) palette(pane.h, !!pane.view);
  hose.sizes(m === 'drop'); showSize(); showTemp(); showWet(); mobile.sync(); dirty = true;
}
$('m-drop').onclick = () => setMode('drop');
$('m-draw').onclick = () => setMode('draw');
$('m-fall').onclick = () => setMode('fall');
$('m-vessel').onclick = () => setMode('vessel');
for (const b of document.querySelectorAll('#vessel-set [data-vessel-shape]')) {
  b.onclick = () => {
    vesselShape = Number(b.dataset.vesselShape);
    for (const x of document.querySelectorAll('#vessel-set [data-vessel-shape]')) x.classList.toggle('on', x === b);
    dirty = true;
  };
}
for (const b of document.querySelectorAll('#vessel-set [data-vessel-wall]')) {
  b.onclick = () => {
    vesselWallPx = Number(b.dataset.vesselWall);
    for (const x of document.querySelectorAll('#vessel-set [data-vessel-wall]')) x.classList.toggle('on', x === b);
    dirty = true;
  };
}
$('vessel-stress-btn').onclick = () => {
  maps.pressure.flip();
  $('vessel-stress-btn').classList.toggle('on', maps.pressure.on);
};
$('m-spark').onclick = () => setMode('spark');
$('m-erase').onclick = () => setMode('erase');
$('m-heat').onclick = () => setMode('heat');
$('m-gun').onclick = () => setMode('gun');
$('m-blob').onclick = () => setMode('blob');
$('work-player').onclick = () => {
  if (!enabled('player') || !blobAvailable()) return;
  $('work-player').blur();
  if (pane.view.runner_state()[5] > 0) {
    workshop.setPlaying(true);
    return;
  }
  entityKind.value = 'player';
  showEntityOptions(blobOptions, 'player');
  setMode('blob');
};
// The heat maps along the bottom: each a button pressed or not, applied to the view as it changes and at each start.
function toggle(id, apply) {
  const b = $(id);
  const t = {
    get on() { return b.getAttribute('aria-pressed') === 'true'; },
    set on(v) { b.setAttribute('aria-pressed', String(!!v)); },
    get disabled() { return b.disabled; },
    set disabled(v) { b.disabled = v; },
    get hidden() { return b.hidden; },
    set hidden(v) { b.hidden = v; },
    flip() { t.on = !t.on; apply(t.on); },
  };
  b.onclick = () => t.flip();
  return t;
}
// One overlay at a time (ADR 0074: 0 none, 1 temperature, 2 pressure): pressing one map lets the other go.
function mapOverlay() {
  const kind = maps.temp.on ? 1 : maps.pressure.on ? 2 : settle.shown() && pane?.view ? 3 : 0;
  if (!pane) return;
  if (pane.view) pane.view.set_overlay(kind);
  else jp.jp_overlay(pane.h, kind);
  dirty = true;
}
// Edge smoothing (ADR 0079): its own button beside quality, kept with the prefs; the GPU draw only.
const smooth = toggle('smooth', (on) => {
  pane?.view?.set_smoothing(on);
  if (on && AA >= 0) pane?.view?.set_smoothing_rule(AA);
  dirty = true;
});
smooth.on = simple.ON ? true : (saved.smooth ?? true);
// HDR and auto exposure (pixel-game-4#195): the footer's hdr button and Y, kept with the prefs; the GPU draw only.
const hdr = toggle('hdr', (on) => { pane?.view?.set_tonemap(on ? TONEMAP : 0); dirty = true; });
hdr.on = simple.ON ? false : !!saved.hdr;
const maps = {
  temp: toggle('map-temp', (on) => { if (on) { maps.pressure.on = false; $('vessel-stress-btn')?.classList.remove('on'); } mapOverlay(); }),
  pressure: toggle('map-pressure', (on) => { if (on) maps.temp.on = false; $('vessel-stress-btn')?.classList.toggle('on', on); mapOverlay(); }),
};
// The size slider steps through the brush select's sizes (the select stays the record for the current tool); sizes
// the tool cannot take are off the slider's end.
slider($('size'));
function showSize() {
  const s = $('brush');
  $('size').max = String(hose.top(s));
  $('size').value = String(s.selectedIndex);
  $('size-px').textContent = `${s.value} px`;
  mobile.sync();
}
$('size').oninput = () => { $('brush').selectedIndex = Number($('size').value); showSize(); dirty = true; };
for (const r of [2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64, 96, 128]) $('brush').add(new Option(`${r} px`, r, false, r === 8));
if (saved.brush && [...$('brush').options].some((o) => o.value === saved.brush)) $('brush').value = saved.brush;
// The materials window folds to its title (pixel-game-4#231) and stays as it was left.
const fold = (on) => { $('mat-win').classList.toggle('folded', on); $('mat-fold').textContent = on ? '+' : '-'; $('mat-fold').setAttribute('aria-expanded', String(!on)); };
fold(!!saved.folded);
$('mat-fold').onclick = () => fold(!$('mat-win').classList.contains('folded'));
maps.temp.on = simple.ON ? false : !!saved.temp;
maps.pressure.on = simple.ON ? false : (!saved.temp && !!saved.pressure);
$('brush').onchange = () => { showSize(); dirty = true; };
addEventListener('keydown', (e) => {
  if (front.ON) { if (front.key(e)) dirty = true; return; }
  if (e.target.closest?.('select, input, textarea') || e.metaKey || e.ctrlKey || !$('ask').hidden || modal.isModalOpen()) return;
  if (mode === 'draw' && shapes.key(e)) { dirty = true; e.preventDefault(); return; }
  // The materials by place, on the key's code so that shift and the digit work on any layout.
  const digit = /^Digit([0-9])$/.exec(e.code);
  if (digit) {
    const slot = ((Number(digit[1]) + 9) % 10) + (e.altKey ? 20 : e.shiftKey ? 10 : 0);
    const b = $('palette').querySelector(`[data-slot="${slot}"]`);
    if (b && !b.disabled) b.click();
    else if (simple.ON && pane) {
      const p = places()[slot];
      const id = p ? materialId(pane.h, p[0]) : 0;
      if (id && offered(pane.h, id, !!pane.view)) choose(mode, id);
    }
    e.preventDefault();
    return;
  }
  if (e.altKey) return;
  // The arrows or WASD: up and down the pressure, left and right the aim.
  if (!e.shiftKey && hose.key(e, true)) { dirty = true; return; }
  const k = e.key.toLowerCase();
  if (e.shiftKey) return;
  if (e.key === '[') stepTemp(-1);
  if (e.key === ']') stepTemp(1);
  if (k === 'k' && !e.repeat) $('pause').click();
  if (k === 'q') setMode('drop');
  if (k === 'b') setMode('draw');
  if (k === 'v' && simple.ON) setMode('fall');
  if (k === 'c' && pane?.view) setMode('vessel');
  if (k === 'f' && pane?.view) setMode('spark');
  if (k === 'e') setMode('erase');
  if (k === 'h' && HEAT_TOOL && !simple.ON) setMode('heat');
  if (k === 'x' && !simple.ON) setMode('gun');
  if (k === 'j' && blobAvailable()) setMode('blob');
  if (k === 'r') $('restart').click();
  if (k === 'g' && !$('res').hidden) pickDensity(DENSITIES[(DENSITIES.indexOf(density) + 1) % DENSITIES.length]);
  if (k === 'i') $('info-btn').click();
  if (k === 't' && !simple.ON && !maps.temp.disabled) maps.temp.flip();
  if (k === 'p' && pane?.view) { maps.pressure.flip(); $('vessel-stress-btn')?.classList.toggle('on', maps.pressure.on); }
  if (k === 'y' && !simple.ON && !hdr.disabled) hdr.flip();
  if (k === 'l' && !simple.ON && pane?.view) { if (settle.flip()) maps.temp.on = maps.pressure.on = false; mapOverlay(); }
});
// The keys drawn in the tools light while held.
for (const [type, down] of [['keydown', true], ['keyup', false]]) {
  addEventListener(type, (e) => {
    const k = { w: 'ArrowUp', s: 'ArrowDown', a: 'ArrowLeft', d: 'ArrowRight' }[e.key.toLowerCase()] ?? e.key;
    document.querySelector(`#keys .cap[data-k="${k}"]`)?.classList.toggle('down', down && !e.target.closest?.('select, input, textarea'));
  });
}
addEventListener('blur', () => { for (const c of document.querySelectorAll('#keys .cap.down')) c.classList.remove('down'); });

// The brush ring in the tool's colour, as in the stylesheet.
const RING = { drop: [92, 200, 255], draw: [255, 210, 63], fall: [123, 227, 130], vessel: [148, 198, 255], spark: [255, 184, 48], erase: [255, 127, 168], heat: [255, 138, 61] };
// The overlay, when something on it changed.
let hadVesselGhost = false;
function overlay() {
  if (!dirty || !over || !pane) return;
  dirty = false;
  const r = brushPx();
  hose.gauge(pane.view, mode === 'drop', r, material);
  const at = !front.ON && pointer.inside && !workshop.isPlaying() && !pointer.rect && (mode !== 'blob' || pointer.erase) ? [pointer.x, pointer.y] : null;
  const marks = at && pane.view && mode === 'drop' ? hose.arrow(at, r) : [];
  const ring = RING[pointer.erase ? 'erase' : mode];
  const ctx = over.getContext('2d');
  if (hadVesselGhost && mode !== 'vessel') {
    ctx.clearRect(0, 0, stroke.w, stroke.h);
    hadVesselGhost = false;
  }
  if (mode === 'vessel') {
    ctx.clearRect(0, 0, stroke.w, stroke.h);
    hadVesselGhost = true;
    if (at) {
      const ro = vesselRadiusPx();
      const ri = Math.max(4 * DENSITY, ro - vesselWallWorldPx());
      const ox = at[0] - stroke.x0, oy = stroke.h - (at[1] - stroke.y0);
      ctx.save();
      ctx.strokeStyle = 'rgba(148, 198, 255, 0.92)';
      ctx.lineWidth = 1.25;
      ctx.setLineDash([4, 3]);
      ctx.beginPath();
      if (vesselShape === 0) {
        ctx.arc(ox, oy, ro, 0, Math.PI * 2);
        ctx.moveTo(ox + ri, oy);
        ctx.arc(ox, oy, ri, 0, Math.PI * 2);
      } else if (vesselShape === 1) {
        ctx.rect(ox - ro, oy - ro, ro * 2, ro * 2);
        ctx.rect(ox - ri, oy - ri, ri * 2, ri * 2);
      } else {
        ctx.moveTo(ox - ro, oy - ro); ctx.lineTo(ox - ro, oy + ro); ctx.lineTo(ox + ro, oy + ro); ctx.lineTo(ox + ro, oy - ro);
        ctx.moveTo(ox - ri, oy - ro); ctx.lineTo(ox - ri, oy + ri); ctx.lineTo(ox + ri, oy + ri); ctx.lineTo(ox + ri, oy - ro);
      }
      ctx.stroke();
      ctx.restore();
    }
    return;
  }
  drawOverlay(ctx, stroke, jp.jp_material_colour(pane.h, material), at, r, marks, ring);
}

// The draw stroke and the eraser along the path since the last tick; true when the pointer was used so.
function brush(erase) {
  const r = brushPx();
  if (pointer.erase) {
    along(pointer.lx, pointer.ly, pointer.x, pointer.y, r, erase);
  } else if (!pointer.shape) {
    along(pointer.lx, pointer.ly, pointer.x, pointer.y, r, (x0, y0, x1, y1) => stroke.add(x0, y0, x1, y1));
    dirty = true;
  }
  pointer.lx = pointer.x; pointer.ly = pointer.y;
}

// The rectangle from the press to the pointer, both pixels included: x0, y0, x1, y1 with the ends exclusive.
function box() {
  const [ax, ay] = pointer.rect;
  return [Math.min(ax, pointer.x), Math.min(ay, pointer.y), Math.max(ax, pointer.x) + 1, Math.max(ay, pointer.y) + 1];
}

// The pointer's command for the coming tick: move the hand, pour, or brush the stroke or the eraser along the path.
// A pour is a rate, so it runs from where the pointer is. A body's rectangle waits for the release.
function tool(h) {
  if (!pointer.down || pointer.rect) return;
  if (pointer.grab) { jp.jp_hand(h, pointer.x, pointer.y); return; }
  if (mode === 'draw' || mode === 'fall' || pointer.erase) { brush((x0, y0, x1, y1) => jp.jp_erase(h, x0, y0, x1, y1)); return; }
  if (mode === 'heat' || mode === 'spark' || mode === 'vessel') return;
  const r = brushPx();
  // From the bottom of the round brush, as the hose leaves its rim (pixel-game-4#68); never below the world's floor,
  // where the sim drops what it spawns. At a world scale the tap runs sqrt(SCALE) times faster in metres, Froude's
  // rule (pour.rs TAP_ROWS_PER_S), so fewer rows a second.
  jp.jp_pour(h, material, pointer.x - (r >> 1), Math.max(0, pointer.y - (r >> 1)), r, ROWS_PER_S * DENSITY / Math.sqrt(SCALE));
}

function draw() {
  const p = pane;
  const ptr = jp.jp_render(p.h);
  // One picture kept and written over; the engine's own memory can't be handed over directly, as it may be shared.
  if (p.picture?.width !== p.w || p.picture?.height !== p.ht) p.picture = new ImageData(p.w, p.ht);
  p.picture.data.set(new Uint8Array(jp.memory.buffer, ptr, p.w * p.ht * 4));
  p.ctx.putImageData(p.picture, 0, 0);
  if (pointer.rect) {
    const [x0, y0, x1, y1] = box();
    p.ctx.strokeStyle = '#e6e7ea';
    p.ctx.lineWidth = 1;
    p.ctx.strokeRect(x0 - jp.jp_view_x0(p.h) + 0.5, p.ht - (y1 - jp.jp_view_y0(p.h)) + 0.5, x1 - x0 - 1, y1 - y0 - 1);
  }
  const world = `${(p.w * SIZE).toFixed(2)} x ${(p.ht * SIZE).toFixed(2)} m`;
  p.label.textContent = `${pixelLabel(SIZE)} pixels  ${world}  t ${p.t.toFixed(2)} s  ${jp.jp_particles(p.h)} particles  ${jp.jp_bodies(p.h)} bodies  ${p.ms.toFixed(1)} ms/tick`;
}

// Frames drawn and ticks stepped in the last whole second, for the status line and the phone's readout.
let fps = 0, frames = 0, fpsFrom = 0, tps = 0, ticked = 0;
// Per frame, smoothed: ms in ticks, ms drawing, and the whole frame's interval, so time spent outside both shows.
let stepMs = 0, drawMs = 0, frameMs = 16.7;

function frame(now) {
  gamepad.poll(now, pad);
  const gap = (now - last) / 1000;
  const real = Math.min(gap, 0.1);
  frameMs = 0.9 * frameMs + 0.1 * (now - last);
  last = now;
  frames++;
  if (now - fpsFrom >= 1000) {
    fps = Math.round(frames * 1000 / (now - fpsFrom));
    tps = Math.round(ticked * 1000 / (now - fpsFrom));
    frames = 0; ticked = 0; fpsFrom = now;
  }
  if (!front.ON) phone.show(fps, tps);
  if (pane?.view) {
    gpuFrame(real, gap);
    if (pane?.view && backdrop.on()) {
      backdrop.refract(pane.view, jp.jp_view_x0(pane.h), jp.jp_view_y0(pane.h), pane.w, pane.ht);
      backdrop.expose(hdr.on ? pane.view.exposure_ev() : 0);
    }
  } else if (!paused && pane && !front.away()) {
    owed += real;
    const t0 = performance.now();
    let stepped = 0;
    while (owed >= TICK_S && performance.now() - t0 < BUDGET_MS) {
      const a = performance.now();
      tool(pane.h);
      pane.t = jp.jp_step(pane.h);
      const ms = performance.now() - a;
      pane.ms = 0.9 * pane.ms + 0.1 * ms;
      if (METRICS) record(pane.h, ms);
      owed -= TICK_S;
      stepped++;
      ticked++;
    }
    stepMs = 0.9 * stepMs + 0.1 * (performance.now() - t0);
    // Work we could not do in time is not owed later: simulated time runs slower instead.
    if (owed > TICK_S) owed = 0;
    simSpent += stepped * TICK_S; realSpent += real;
    const rate = realSpent > 0 ? simSpent / realSpent : 1;
    const why = gpuWhy ? `  (not webgpu: ${gpuWhy})` : '';
    $('status').textContent = `physics v${jp.jp_physics_version()}  cpu wasm${why}  ${THREADS} thread${THREADS > 1 ? 's' : ''}  sim/real ${rate.toFixed(2)}  ${fps} fps  frame ${frameMs.toFixed(1)} = step ${stepMs.toFixed(1)} + draw ${drawMs.toFixed(1)} + other ${Math.max(0, frameMs - stepMs - drawMs).toFixed(1)} ms`;
    const d = performance.now();
    // No tick, no new picture: a 120 Hz screen asks twice for each one.
    if (stepped || pointer.rect) draw();
    session.after(null, fps);
    if (METRICS) plot();
    drawMs = 0.9 * drawMs + 0.1 * (performance.now() - d);
    if (realSpent > 2) { simSpent *= 0.5; realSpent *= 0.5; }
  }
  // Paused, the stroke and the eraser still follow the pointer.
  if (pane && !pane.view && paused && (mode === 'draw' || mode === 'fall' || pointer.erase)) tool(pane.h);
  if (pane?.guns) pane.guns.draw(true);
  if (pane?.view && !pane.replay) workshop.draw();
  if (front.ON) { overlay(); front.frame(now); }
  else { overlay(); if (pane) cursor.draw(mode, material ? jp.jp_material_colour(pane.h, material) : 0, pointer.inside && !control.driving() && !workshop.isPlaying(), pointer.down, pointer.erase, heatSign); }
  requestAnimationFrame(frame);
}

// Up to two ticks a frame, each submitted on its own, then one picture. The GPU's time is not visible from here:
// when it falls behind, frames come further apart and sim/real drops. Behind for BEHIND_S, the frame takes one tick,
// so the pointer stays live while simulated time slows, and the status line says so. A failure goes to the CPU path.
const BEHIND_RATE = 0.8, BEHIND_S = 3;
let behindFor = 0;
// The guard (docs/learnings/gpu-hangs.md): a GPU stuck on one frame can freeze the whole machine, so the run pauses
// and says why, before the next frame asks for more, on two frames in a row over STALL_S apart while the tab is in
// view; a body past RUNAWAY_M_S (a fall of 45 m, far beyond any box); or matter past it and SPLASH times the hose's
// top speed in quadrature (ADR 0051: a full jet splashes at up to 1.4 times its 28.8 m/s), for FAST_S, or at once past
// BLOWUP_M_S, where the substeps reach their cap (cfl 4 cells x 64 substeps x 60 ticks at 1.5 cm, 230 m/s). Water
// squeezed out from under a landing plank leaves at several times the plank's speed for a few ticks: a splash.
// The speeds are cells a tick at heart (the substep cap is in cells): at a world scale (pixel-game-4#218) they are the
// same cells a tick, so x1 is unchanged and x10 pauses at ten times the metres a second, as its ceiling is ten times.
const RETRY_MS = 900, STALL_S = 0.5, RUNAWAY_M_S = 30, SPLASH = 1.5, FAST_S = 0.5, BLOWUP_M_S = 200;
// Frames since the GPU run started (the first few include the build), slow frames in a row, seconds matter was fast.
let guarded = '', hidden = false, gpuRun = 0, slow = 0, fastFor = 0;
document.addEventListener('visibilitychange', () => { hidden = true; });
function gpuFrame(real, gap) {
  const p = pane;
  let ticks = 0;
  if (!p.replay && (front.away() || workshop.heldFrame(modal.isModalOpen() || menu.state().open || !!layeredRadialState().open))) {
    // Do not accumulate simulation debt while the player cannot act.
    owed = 0;
  } else if (!paused) {
    owed += real;
    const maxTicks = (simple.ON && phone.on) || behindFor >= BEHIND_S ? 1 : 2;
    ticks = Math.min(maxTicks, Math.floor(owed / TICK_S));
    owed -= ticks * TICK_S;
    if (owed > TICK_S) owed = 0;
    ticked += ticks;
  } else if (film.step()) ticks = 1;
  let why = null;
  const r = brushPx();
  const pour = pointer.down && !pointer.erase && !pointer.push && mode === 'drop';
  try {
    const didEdit = pointer.down && !pointer.push && (pointer.erase || mode === 'draw' || mode === 'fall') && !p.replay;
    if (didEdit) brush((x0, y0, x1, y1) => p.view.erase(x0, y0, x1, y1));
    if (pointer.down && !pointer.push && !pointer.erase && mode === 'heat' && !p.replay) { if (heatSign === 0) p.view.light(pointer.cx, pointer.cy, r); else p.view.warm(pointer.cx, pointer.cy, r, heatSign * levelShare(p.view) * cursor.power()); }
    if (ticks > 0 && !p.replay) {
      if (p.sparkPress) {
        p.view.spark(...p.sparkPress, r);
        p.sparkPress = null;
      } else if (pointer.down && !pointer.push && !pointer.erase && mode === 'spark') {
        p.view.spark(pointer.cx, pointer.cy, r);
      }
    }
    if (!p.replay) {
      if(workshop.following() && pointer.sampled && pointer.inside)p.at({clientX:pointer.clientX,clientY:pointer.clientY,pointerType:pointer.touch?'touch':'mouse'});
      workshop.input(pointer,ticks);
    }
    const expBusy = !p.replay && (!paused || ticks > 0) && (p.view.explosives_busy() || p.view.vessels_busy());
    // The weapons: each tick every host's mount (its trigger and reload) and the rounds in flight, before the engine's
    // tick runs. The loose matter is sensed (a copy of the particles, a few frames old) only while a host is driven, a
    // mount is busy, something is still flying, or energetic/vessel pressure tracking is active.
    if (p.guns && !p.replay && (control.driving() || control.busy() || p.guns.busy())) {
      p.view.sense();
      for (let i = 0; i < ticks; i++) { control.step(TICK_S); p.guns.tick(TICK_S); }
    } else if (!p.replay && (p.view.growth_needs_sense() || p.view.entities_active() || mode === 'blob' || (front.ON && (paused || mode === 'spark')) || (p.guns && (characters.busy() || expBusy)))) p.view.sense();
    // Paused, the public page lays the material down where the pointer goes, and nothing moves until Play.
    if (front.ON && paused && pour && !p.replay) {
      const [x, y] = p.laid ?? [pointer.cx, pointer.cy];
      if (p.view.place_paused(material, x, y, pointer.cx, pointer.cy, r)) { p.view.tick_held(); p.presentNow(); }
      p.laid = [pointer.cx, pointer.cy];
    } else p.laid = null;
    if (p.replay) {
      ticks = p.replay.done ? 0 : p.replay.step(p.view, p.canvas, replaySpeed);
      if (p.replay.done && !globalThis.jpReplay.done) globalThis.jpReplay.done = { frames: p.replay.i, ticks: p.view.ticks(), compare: p.replay.compare() };
    } else if (!simple.ON || ticks > 0 || didEdit || gpuRun === 0 || p.needPresent()) {
      p.view.frame(ticks, pointer.cx, pointer.cy, pour, pointer.down && pointer.push, r, material, hose.aimRad(), hose.pressure(p.view, r));
    }
    if (p.guns && !p.replay && p.view.runner_events_ready()) p.guns.ingestRunner(p.view.take_runner_events_v1());
    if (p.guns && !p.replay && p.view.has_explosive_fx()) {
      const fx = p.view.take_explosive_fx();
      if (fx.length) p.guns.ingestExplosives(fx);
    }
    if (p.guns && !p.replay) {
      p.guns.updateVesselStress(maps.pressure.on);
    }
    if (!simple.ON || session.recording()) session.after(p.view, fps);
    if (!simple.ON) film.keep(p.canvas, ticks, p.view.ticks(), p.view.seconds());
    why = p.view.failed() ?? null;
  } catch (e) {
    why = e?.message ?? String(e);
  }
  if (why) {
    console.warn('webgpu failed, falling back:', why);
    crash.report('gpu_lost', { why, density: DENSITY });
    gpuWhy = why.split('\n')[0];
    if (DENSITY === 3) ultraFailed(gpuWhy);
    else path = 'cpu';
    start();
    return;
  }
  const [matter, body] = [p.view.vmax(), p.view.body_speed()];
  const vmax = Math.max(matter, body);
  gpuRun++;
  slow = gap > STALL_S && !hidden && gpuRun > 3 ? slow + 1 : 0;
  fastFor = matter > Math.hypot(RUNAWAY_M_S * SCALE, SPLASH * p.view.hose_speed(1e30, material, 1)) ? fastFor + real : 0;
  const stalled = slow >= 2;
  const runaway = !(body <= RUNAWAY_M_S * SCALE) || !(matter <= BLOWUP_M_S * SCALE) || fastFor > FAST_S;
  if (!paused && (stalled || runaway)) {
    const blame = materials.blame();
    guarded = (stalled ? `paused: frames took ${(gap * 1000).toFixed(0)} ms` : `paused: runaway, ${vmax.toFixed(0)} m/s`) + blame;
    setPaused(true);
    pauseSign.onGuard({ kind: stalled ? 'stalled' : 'runaway', gapMs: (gap * 1000).toFixed(0), vmax: vmax.toFixed(0), blame });
    crash.report('guard', { kind: stalled ? 'stalled' : 'runaway', gapMs: Math.round(gap * 1000), vmax: +vmax.toFixed(1), streak: pauseSign.state().streak });
    // A visitor's busy computer is not a broken game: carry on by itself, twice, then stay paused and ask.
    if (front.ON && stalled && pauseSign.state().streak) { const p0 = pane; setTimeout(() => { if (guarded && paused && pane === p0) setPaused(false); }, RETRY_MS); }
  } else {
    pauseSign.tick(real, paused);
  }
  if (!paused) guarded = '';
  if ($('notice').textContent !== guarded) $('notice').textContent = guarded;
  hidden = false;
  simSpent += ticks * TICK_S; realSpent += real;
  const rate = realSpent > 0 ? simSpent / realSpent : 1;
  if (realSpent > 2) { simSpent *= 0.5; realSpent *= 0.5; }
  behindFor = paused || rate >= BEHIND_RATE ? 0 : behindFor + real;
  if (front.ON && !paused && grade.played(real, rate, behindFor >= BEHIND_S, p.view.particles())) { p.view.set_smoothing(false); backdrop.still(); }
  const behind = behindFor >= BEHIND_S ? '  behind real time, one tick a frame' : '';
  p.t = p.view.seconds();
  const guard = (guarded ? `  ${guarded}` : '') + (p.replay ? `  replay ${p.replay.i}/${p.replay.until}${p.replay.done ? ' done' : ''}` : '');
  $('status').textContent = `physics v${jp.jp_physics_version()}  webgpu ${p.adapter}${behind}${guard}  sim/real ${rate.toFixed(2)}  ${fps} fps  frame ${frameMs.toFixed(1)} ms  substeps ${p.view.substeps()}  vmax ${vmax.toFixed(2)} m/s${settle.text(p.view)}`;
  const world = `${(p.w * SIZE).toFixed(2)} x ${(p.ht * SIZE).toFixed(2)} m`;
  p.label.textContent = `${pixelLabel(SIZE)} pixels  ${world}  t ${p.t.toFixed(2)} s  ${p.view.particles()} particles  gpu solver`;
}

// tools/watch.sh rewrites build.txt after each rebuild; reload onto it, keeping the start.
let build = null;
setInterval(async () => {
  const r = await fetch('viewer/build.txt', { cache: 'no-store' }).catch(() => null);
  if (!r?.ok || r.headers.get('content-type')?.startsWith('text/html')) return;
  const b = await r.text();
  if (build !== null && b !== build) {
    sessionStorage.setItem('jp-start', $('start').value);
    location.reload();
  }
  build = b;
}, 1000);
// Over the stored choices the reload keeps its own. The path is not a choice: WebGPU where the browser has it, the
// CPU with ?gpu=0, without WebGPU, or after a failure (gpuFrame).
const has = (sel, v) => [...$(sel).options].some((o) => o.value === v);
for (const n of START_NAMES) $('start').add(new Option(n, n));
const keptStart = simple.ON ? 'empty' : (new URLSearchParams(location.search).get('start') ?? sessionStorage.getItem('jp-start') ?? saved.start ?? 'empty');
$('start').value = has('start', keptStart) ? keptStart : 'empty';
// The same choice in the top bar, asked first as a new quality is.
for (const n of START_NAMES) $('scn').querySelector('[role=listbox]').insertAdjacentHTML('beforeend', `<button role="option" data-value="${n}"><span class="nm">${n}</span></button>`);
const scn = dropdown($('scn'), pickStart);
scn.show($('start').value);
function pickStart(n) { ask(`This will restart the simulation with ${n}.`, 'restart', () => { $('start').value = n; $('start').onchange(); }); }
if (new URLSearchParams(location.search).get('gpu') === '0' || !navigator.gpu) path = 'cpu';
// The backdrop (backdrop.js): swapped in place, the sim untouched, and kept.
const BACKDROPS = backdrop.NAMES;
backdrop.choose(twin.ON ? saved.backdrop ?? twin.BACKDROP : (front.ON && front.firstSky(PLAYGROUNDS)) || saved.backdrop);
const backdropList = $('bkd').querySelector('[role=listbox]');
for (const name of BACKDROPS) {
  const option = document.createElement('button');
  option.type = 'button';
  option.setAttribute('role', 'option');
  option.dataset.value = name;
  const label = document.createElement('span');
  label.className = 'nm';
  label.textContent = backdrop.label(name);
  option.append(label);
  backdropList.append(option);
}
const bkd = dropdown($('bkd'), pickBackdrop);
bkd.show(backdrop.current());
function pickBackdrop(n) {
  backdrop.use(n);
  bkd.show(backdrop.current());
  if (pane) margin.paint(pane.canvas, simple.ON || phone.on);
}
control.mount($('bkd'), (x, y) => { const r = pane?.canvas.getBoundingClientRect(); return r && [r.left + (x - jp.jp_view_x0(pane.h)) * r.width / pane.w, r.top + (pane.ht - (y - jp.jp_view_y0(pane.h))) * r.height / pane.ht]; }, () => pane?.view, {
  world: (cx, cy) => { if (!pane) return null; pane.at({ clientX: cx, clientY: cy }); return [pointer.x, pointer.y]; },
  front: () => pane?.guns ?? null,
  paused: () => paused,
  changed: () => showSets(pane?.guns),
  palette: () => (pane ? picked.drop || materialId(pane.h, 'water') || 0 : 0),
});
match.mount({ hosts: control.hosts, view: () => pane?.view, place: control.place, choose: control.choose, restart: () => $('restart').click() });
characters.mount(() => pane?.view, (cx, cy) => { if (!pane) return null; pane.at({ clientX: cx, clientY: cy }); return [pointer.x, pointer.y]; },
  () => pane && [jp.jp_view_x0(pane.h), jp.jp_view_y0(pane.h), pane.w, pane.ht]);
// Quality: the sandbox's pixels per play pixel, low 1 (1.5 cm), high 2 (0.75 cm), ultra 3 (0.5 cm). G steps through.
const DENSITIES = ['1', '2', '3'];
if (simple.ON && phone.on) density = '1';
else if (DENSITIES.includes(saved.density)) density = saved.density;
const quality = dropdown($('res'), pickDensity);
function setDensity(d) {
  density = DENSITIES.includes(d) ? d : '1';
  quality.show(density);
}
setDensity(density);
// A new quality is a new world: asked first, in the page's own dialog. Ultra carries a warning.
function pickDensity(d) {
  if (density === d) return;
  if (d === '3') ask('Ultra only runs well on high-end systems. This will restart the simulation.', 'restart on ultra', () => { setDensity(d); start(); });
  else ask('This will restart the simulation. Are you sure?', 'restart', () => { setDensity(d); start(); });
}
// Ultra that the GPU will not open, or loses mid-run, goes back to high with the reason rather than crawling on the CPU.
// The world scale (pixel-game-4#218): the play pixel 1.5 cm times it. The menu (pixel-game-4#267) is x1 (test, the
// harness's physics scale), the game scale (pixel-game-4#251, ADR 0107: x2.5, 3.75 cm, the vehicles drawn as at x10
// and their physics a quarter of it), x4, x10 and x25; x100 and x1000 left it (Robin, 7 Nov: "make 100x 25x") and
// stay reachable by `?scale=`, which takes any positive number for side-by-side trials (x0.625 is the game scale's 4x
// clock). Every law reads the pixel's metres; a new scale is a new world, asked first.
const SCALES = ['1', '2.5', '4', '10', '25'];
const GAME_SCALE = '2.5';
// Twin Peaks opens at x1: its paddle's stroke and period are in pixels and were tuned there (0.23 m/s peak); at x2.5
// the same stroke is 2.5 times as fast. `?scale=` still overrides. POTENTIAL: the paddle's path in metres.
const TWIN_SCALE = '1';
const anyScale = (v) => (v && Number.isFinite(Number(v)) && Number(v) > 0 ? String(Number(v)) : null);
const urlScale = anyScale(new URLSearchParams(location.search).get('scale'));
if (simple.ON) scale = GAME_SCALE;
else if (urlScale) scale = urlScale;
else if (SCALES.includes(saved.scale)) scale = saved.scale;
else scale = twin.ON ? TWIN_SCALE : GAME_SCALE;
const scales = dropdown($('scl'), pickScale);
function setScale(k) {
  scale = anyScale(k) ?? GAME_SCALE;
  scales.show(scale);
  if (!SCALES.includes(scale)) $('scl').querySelector('.now').textContent = `x${scale}`;
}
setScale(scale);
function pickScale(k) {
  if (scale === k) return;
  const m = PLAY_M * Number(k);
  ask(`A ${m < 1 ? `${+(m * 100).toFixed(1)} cm` : `${+m.toFixed(1)} m`} pixel: the sandbox becomes ${+(408 * m).toFixed(1)} m wide. This will restart the simulation.`, 'restart', () => { setScale(k); start(); });
}
function ultraFailed(why) {
  setDensity('2');
  ask(`Ultra did not run on this GPU: ${why.split('. ')[0]}. Back on high.`, 'ok', () => {}, true);
}
// The dialog: `text`, cancel and `yes`; Escape cancels, Enter confirms. `alone` shows the one button.
function ask(text, yes, then, alone = false) {
  const d = $('ask');
  $('ask-text').textContent = text;
  $('ask-yes').textContent = yes;
  $('ask-no').hidden = alone;
  d.hidden = false;
  $('ask-yes').focus();
  const close = (ok) => {
    d.hidden = true;
    removeEventListener('keydown', key, true);
    if (ok) then();
  };
  const key = (e) => {
    if (e.key === 'Escape' || e.key === 'Enter') { e.preventDefault(); e.stopPropagation(); close(e.key === 'Enter'); }
    else e.stopPropagation();
  };
  addEventListener('keydown', key, true);
  $('ask-yes').onclick = () => close(true);
  $('ask-no').onclick = () => close(false);
  d.onclick = (e) => { if (e.target === d) close(false); };
}

// Save: the whole state as a file to load back here or hand to `jp state`. The file is named for scene and tick.
function stem() {
  const tick = new Float64Array(jp.memory.buffer, jp.jp_metrics(pane.h), 1)[0];
  return `jp-${(SCENES[scene] ?? scene).replace(/ /g, '-')}-t${tick}`;
}
$('save').onclick = () => {
  const n = jp.jp_save(pane.h);
  download(new Blob([new Uint8Array(jp.memory.buffer, jp.jp_saved(pane.h), n).slice()]), `${stem()}.jpstate`);
};
$('load').onclick = () => $('file').click();
$('file').onchange = (e) => { e.target.files[0]?.arrayBuffer().then(start); e.target.value = ''; };

$('start').onchange = () => { sessionStorage.setItem('jp-start', $('start').value); scn.show($('start').value); scene = '3'; start(); };
$('restart').onclick = () => start();
// The pause button shows play while paused; frames.js reads aria-pressed for the state.
function setPaused(on) {
  if (on && pane) pane.sparkPress = null;
  paused = on;
  const b = $('pause');
  b.setAttribute('aria-pressed', String(on));
  b.dataset.icon = on ? 'play' : 'pause';
  b.title = on ? 'resume (K)' : 'pause (K)';
  $('play-pause').textContent=on?'▶':'Ⅱ';
  b.setAttribute('aria-label', on ? 'resume' : 'pause');
  icons.fill(b.parentElement);
  pauseSign.setPaused(on);
}
$('pause').onclick = () => setPaused(!paused);
$('rec').onclick = () => session.toggle();
// The info inset: the readings as a list, from the status line, the label and the hose's line, while it is open.
$('info-btn').onclick = () => {
  const open = $('info').hidden;
  $('info').hidden = !open;
  $('info-btn').setAttribute('aria-pressed', String(open));
  if (open) readings();
};
function readings() {
  if ($('info').hidden) return;
  const rows = [];
  for (const id of ['status', 'label', 'hose-info']) {
    for (const part of $(id).textContent.split(/ {2,}/)) {
      const t = part.trim();
      if (!t) continue;
      // "physics v8", "sim/real 1.00", "120 fps": the word that names it becomes the key.
      // The path, the world's size and a bare word take their own keys.
      if (/^(webgpu|cpu)\b/.test(t)) { rows.push(['path', t]); continue; }
      if (/^[\d.]+ x [\d.]+ m$/.test(t)) { rows.push(['world', t]); continue; }
      if (!/\d/.test(t)) { rows.push(['', t]); continue; }
      const m = t.match(/^([a-z/]+(?: [a-z]+)?) (.+)$/i) ?? t.match(/^(.+?) ([a-z/]+)$/i);
      rows.push(m && /^[\d.\-+]/.test(m[1]) ? [m[2], m[1]] : m ? [m[1], m[2]] : ['', t]);
    }
  }
  const dl = $('stats');
  dl.replaceChildren(...rows.flatMap(([k, v]) => {
    const dt = document.createElement('dt'), dd = document.createElement('dd');
    dt.textContent = k; dd.textContent = v;
    return [dt, dd];
  }));
}
setInterval(readings, 250);
// ?replay=<id> plays a saved recording (ADR 0049) up to its stop, &speed=n as fast; jpReplay.done holds the
// comparison with what was recorded when it ends.
const replayId = new URLSearchParams(location.search).get('replay');
const replaySpeed = Number(new URLSearchParams(location.search).get('speed') ?? 1);
let replaying = null;
globalThis.jpReplay = { done: null };
if (replayId) {
  replaying = await session.load(replayId).catch((e) => { $('status').textContent = $('notice').textContent = `replay failed: ${e.message}`; return null; });
  if (replaying) {
    scene = String(replaying.meta.scene);
    $('start').value = replaying.meta.start;
    path = 'webgpu';
    setScale(String(replaying.meta.scale ?? GAME_SCALE));
    setDensity(String(Math.round(PLAY_M * (replaying.meta.scale ?? 1) / (replaying.meta.size_m ?? PLAY_M))));
    $('rec').disabled = true;
  }
}
// A replay does not touch the stored settings.
prefs.init(() => pane && !replaying && {
  mode, heat: heatSign, heatLevel: heatLevel === null ? null : LEVELS[heatLevel], hose: hose.prefs(), brush: $('brush').value, sizes: { ...toolSize, [mode]: $('brush').value }, density, scale, smooth: smooth.on, hdr: hdr.on, temp: maps.temp.on, pressure: maps.pressure.on, folded: $('mat-win').classList.contains('folded'),
  blob: { pressure: Number(blobPressure.value), size: Number(blobSize.value), random: blobColour.checked, shape: Number(blobShape.value), kind: entityKind.value, fill: gelatinLiquid, gelatinSize: Number(gelatinSize.value) },
  start: $('start').value, backdrop: backdrop.stored(), picked: { ...savedPicks, ...Object.fromEntries(Object.entries(picked).filter(([, id]) => id).map(([m, id]) => [m, materialName(pane.h, id)])) },
}, activate, () => mode, !replaying);
icons.fill();
pauseSign.init({ simpleOn: simple.ON, plainOn: front.ON, phoneOn: phone.on, ask, restart: () => { setPaused(false); start(); } });
mobile.setup({
  simpleOn: simple.ON && !front.ON,
  phoneOn: phone.on,
  setMode,
  blobAvailable,
  blobOptions: mobileBlobOptions,
  pickMaterial: (id) => choose(mode, id),
  setBrushIndex: (i) => {
    const s = $('brush');
    s.selectedIndex = Math.max(0, Math.min(hose.top(s), i));
    showSize();
    dirty = true;
  },
  setHoseLevel: (share) => { hose.set(hose.aimRad(), share); dirty = true; },
  setHoseAim: (rad) => { hose.point(rad); dirty = true; },
  tempState: () => ({
    on: !$('temp-set').hidden && tempStops.length > 0,
    index: Number($('temp-s').value) || 0,
    max: Math.max(0, tempStops.length - 1),
    marks: tempStops.flatMap((s, k) => (s.mark ? [k] : [])),
    label: $('temp-s-v').textContent || 'default',
  }),
  setTempIndex: (i) => {
    if (!tempStops.length) return;
    const k = Math.max(0, Math.min(tempStops.length - 1, i));
    $('temp-s').value = String(k);
    tempKept = tempStops[k].c;
    tempApply();
  },
  brushState: () => {
    const s = $('brush');
    const h = pane?.h;
    const has = h != null && material > 0;
    const matName = has ? materialName(h, material) : '';
    const tileMap = has ? tiles(jp, [material]) : null;
    const tileUrl = tileMap?.get(material)?.toDataURL() ?? '';
    const colour = has ? `#${jp.jp_material_colour(h, material).toString(16).padStart(6, '0')}` : '';
    return { mode, index: s.selectedIndex, maxIndex: hose.top(s), px: Number(s.value), level: hose.level(), aim: hose.aimRad(), materialName: matName, tileUrl, colour };
  },
  materialsForModal: () => {
    const h = pane?.h;
    if (h == null) return { mode, currentId: material, items: [] };
    const gpuPath = !!pane.view;
    const shown = places();
    const all = tiles(jp, shown.filter(Boolean).map(([n]) => materialId(h, n)).filter(Boolean));
    const items = [];
    for (const p of shown) {
      if (!p) continue;
      const [name, desc] = p;
      const id = materialId(h, name);
      if (!id || !offered(h, id, gpuPath)) continue;
      const solid = jp.jp_material_family(h, id) === 0;
      if (mode === 'draw' && !solid) continue;
      if (mode === 'drop' && solid) continue;
      const [short, facts] = FACTS[name] ?? [name, desc];
      const colour = `#${jp.jp_material_colour(h, id).toString(16).padStart(6, '0')}`;
      items.push({ id, name, short, facts, colour, tileUrl: all.get(id)?.toDataURL() ?? '', solid });
    }
    return { mode, currentId: material, items };
  },
});
// The CPU engine as a scene's painter (playgrounds.js): ground and loose matter only.
function painter(h) {
  const x = jp.jp_view_x0(h), y = jp.jp_view_y0(h), all = Array.from({ length: jp.jp_material_count(h) }, (_, i) => ({ id: i + 1, name: materialName(h, i + 1) }));
  return { materials: () => JSON.stringify(all), paint: (id, x0, y0, x1, y1) => jp.jp_fill(h, id, x + x0, y + y0, x + x1, y + y1) };
}
front.setup({
  pane: () => pane,
  pointer,
  scenes: PLAYGROUNDS,
  brushPx,
  playWidth: () => pane.w / DENSITY,
  metre: () => PLAY_M * SCALE / DENSITY,
  paused: () => paused,
  setPaused,
  dirty: () => { dirty = true; },
  start: (id) => start(null, id),
  setMode,
  // A solid drawn to fall keeps its own mode; choose() settles the rest.
  choose: (m, id) => choose(m, id),
  blobs: blobAvailable,
  blob: (n) => { entityKind.value = 'blob'; blobSize.value = String(n); },
  sky: () => backdrop.current(),
  backdrop: (sky) => pickBackdrop(sky),
  lay: (id, calm) => { layPlayground(id, pane.view ?? painter(pane.h), pane.w, pane.ht, 4 * DENSITY, calm); pane.presentNow?.(); dirty = true; },
  materials: () => {
    const h = pane.h;
    const shown = places().filter(Boolean).map(([name]) => ({ name, id: materialId(h, name) })).filter((m) => m.id && offered(h, m.id, !!pane.view));
    const all = tiles(jp, shown.map((m) => m.id));
    return shown.map((m) => ({ ...m, tile: all.get(m.id), solid: jp.jp_material_family(h, m.id) === 0, grain: jp.jp_material_family(h, m.id) === 2 }));
  },
  names: () => Object.fromEntries(JSON.parse(pane.view.materials()).map(({ id, name }) => [id, name])),
  // The CPU engine as Undo and Clear know the GPU's (front/undo.js): its whole state is copied at once.
  // Room is asked for before the memory is looked at: asking can move it.
  cpu: () => pane && !pane.view && {
    ticks: () => jp.jp_tick(pane.h),
    hold_setup: () => {
      const n = jp.jp_save(pane.h), bytes = new Uint8Array(jp.memory.buffer, jp.jp_saved(pane.h), n).slice();
      return { take: () => bytes, failed: () => false, free: () => {} };
    },
    load_setup_snapshot: (bytes) => {
      { const to = jp.jp_inbox(bytes.length); new Uint8Array(jp.memory.buffer, to, bytes.length).set(bytes); }
      if (jp.jp_restore(pane.h)) draw(); else start();
    },
    return_held_blobs: () => {},
    tick_held: () => {},
  },
});
crash.init({
  phoneOn: phone.on,
  snapshot: () => ({
    mode,
    material: pane?.h != null && material ? materialName(pane.h, material) : '',
    density,
    paused,
    fps,
    tps,
    frameMs: +frameMs.toFixed(1),
    canvas: pane?.canvas ? [pane.canvas.width, pane.canvas.height] : null,
    win: [innerWidth, innerHeight],
    layout: simple.viewport(),
    zoom: +(window.visualViewport?.scale ?? 1).toFixed(2),
    threads: THREADS,
    status: $('status')?.textContent ?? '',
    label: $('label')?.textContent ?? '',
  }),
});
setups.init({
  canPlaygrounds: () => !!pane?.view?.entities_supported() && !pane.replay,
  loadPlayground: async (id) => {
    scene = '3';
    await start(null, id);
    if (!pane?.view) throw new Error('WebGPU is required to load this playground');
  },
  removeWalls: () => {
    if (pane?.view?.remove_walls()) pane.openWalls();
  },
  onError: (error) => { $('notice').textContent = error.message; },
  view: () => pane?.view ?? null,
  scale: () => scale,
  backdrop: () => backdrop.current(),
  paused: () => paused,
  prepare: async ({ density: wantD, scale: wantS, backdrop: wantB }) => {
    if (wantB && wantB !== backdrop.current()) pickBackdrop(wantB);
    const dStr = wantD ? String(wantD) : density;
    const sStr = !simple.ON && wantS ? String(wantS) : scale;
    const needRestart = (DENSITIES.includes(dStr) && dStr !== density) || (sStr !== scale) || !pane?.view;
    if (needRestart) {
      if (DENSITIES.includes(dStr)) setDensity(dStr);
      if (!simple.ON && wantS) setScale(sStr);
      await start();
    }
  },
  afterLoad: (doc) => {
    if (pane?.guns) {
      pane.guns.flashes.length = 0;
      pane.guns.waves.length = 0;
      pane.guns.sparks.length = 0;
      pane.guns.vesselStress = null;
      pane.guns.vesselStressRevision = -1;
    }
    setPaused(!!doc.paused);
    dirty = true;
  },
});
const wantSetup = new URLSearchParams(location.search).get('setup');
// A built-in link needs only one sandbox and no saved-setup request.
const initialPlayground = scene === '3' && !replaying && PLAYGROUNDS.find(p => p.id === wantSetup);
start(null, front.ON ? undefined : initialPlayground?.id).then(() => {
  if (front.ON) return;
  modal.mountIntro({
    simpleOn: simple.ON, phoneOn: phone.on,
    presets: blobAvailable() ? PLAYGROUNDS : [],
    auto: !wantSetup && !replaying,
    onLoad: id => setups.loadById(id).catch(error => { $('notice').textContent = error.message; }),
  });
  if (initialPlayground && blobAvailable()) setups.selectPlayground(initialPlayground);
  else if (wantSetup && !wantSetup.startsWith('@')) setups.loadById(wantSetup).catch((e) => console.warn('setup load failed:', e));
});
requestAnimationFrame(frame);
