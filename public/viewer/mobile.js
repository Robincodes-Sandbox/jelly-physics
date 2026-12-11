// Full-screen touch phone layout for simple mode (simple.ON && phone.on).
// Canvas fills 100% of the viewport; controls float over the top:
//   - circular materials button -> opens large scrollable pixel modal
//   - 4 tool buttons with icons and text labels (hose, fixed, fall, erase)
//   - brush/aim button -> opens compact panel with size, strength, and circular drag-handle direction dial
//   - utility row (restart, pause, quality dropdown with label, hall/mountain/forest buttons, help, info)

import * as icons from './icons.js';
import { slider } from './slider.js';
import * as modal from './modal.js';

const SVG = 'http://www.w3.org/2000/svg';
const DIAL_R = 44;
const DIAL_C = 62;

let active = false;
let api = null;
let matBtn = null;
let toolBtns = {};
let tuneBtn = null;
let tuneLabel = null;
let tunePanel = null;
let sizeSlider = null;
let sizeVal = null;
let strSlider = null;
let strVal = null;
let strRow = null;
let tempSliderEl = null;
let tempVal = null;
let tempRow = null;
let tuneSizeBadge = null;
let dirWrap = null;
let dirVal = null;
let dialLine = null;
let dialHead = null;
let dialKnob = null;
let dialSvg = null;

export function setup(deps) {
  api = deps;
  if (!api.simpleOn || !api.phoneOn) return;
  active = true;

  const css = document.createElement('style');
  css.id = 'mobile-simple-css';
  css.textContent = `
/* Replace old split-screen phone layout with full-bleed canvas + floating top controls.
   Disable double-tap zoom everywhere while keeping two-finger pinch zoom working (including over the canvas). */
html, body.simple.phone, body.simple.phone button, body.simple.phone select, body.simple.phone header, body.simple.phone #mob-bar { touch-action: manipulation; }
body.simple.phone canvas { touch-action: pinch-zoom; }
body.simple.phone .steps, body.simple.phone svg.dial { touch-action: none; }
body.simple.phone #app { padding: 0; display: block; height: auto; }
body.simple.phone #stage { display: block; padding: 0; }
body.simple.phone #tools { display: none !important; }
body.simple.phone #readout { display: none; }

#mob-bar {
  position: fixed;
  top: calc(env(safe-area-inset-top) + 6px);
  left: 8px; right: 8px;
  z-index: 12;
  display: flex; align-items: center; gap: 5px;
  pointer-events: none;
}
#mob-bar > * { pointer-events: auto; }

/* Square, slightly wider materials button with pixel tile and "material" label at the bottom. */
#mob-mat {
  width: 58px; height: 44px; flex: none;
  border-radius: 0;
  padding: 0;
  border: 2px solid var(--ink);
  box-shadow: 2px 2px 0 #000;
  background-color: var(--panel);
  background-image: var(--tile);
  background-size: 100% 100%;
  image-rendering: pixelated;
  position: relative;
  display: flex; align-items: flex-end; justify-content: center;
  overflow: hidden;
}
#mob-mat .mat-lbl {
  width: 100%;
  padding: 1px 0;
  background: #0d0f14e0;
  color: var(--ink);
  font-size: 8.5px; line-height: 11px;
  text-transform: uppercase; letter-spacing: .04em;
  text-align: center;
  pointer-events: none;
}
#mob-mat:active { transform: translate(1px, 1px); }

/* Tool buttons with crisp pixel icon + text label. */
.mob-tool {
  flex: 1 1 0; min-width: 0; height: 44px;
  padding: 2px 3px;
  display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 2px;
  background: #151821e6;
}
.mob-tool .m-lbl {
  display: block;
  font-size: 9.5px; line-height: 11px;
  text-transform: uppercase; letter-spacing: .03em;
  color: var(--dim);
  white-space: nowrap;
}
.mob-tool.on {
  background: color-mix(in srgb, var(--c) 24%, #151821);
  border-color: var(--c);
  box-shadow: 2px 2px 0 var(--c);
}
.mob-tool.on .m-lbl { color: #fff; }
#mob-drop { --c: var(--hose); }
#mob-draw { --c: var(--draw); }
#mob-fall { --c: #7be382; }
#mob-vessel { --c: #94c6ff; }
#mob-growth { --c: #9fca80; }
#mob-blob { --c: #98e56b; }
#mob-growth[hidden], #mob-blob[hidden] { display: none; }
#mob-spark { --c: #ffb830; }
#mob-erase { --c: var(--erase); }
#mob-tune-btn {
  flex: 0 0 auto; width: 64px; height: 44px;
  padding: 2px 4px;
  display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 2px;
  background: #151821eb;
  border-color: color-mix(in srgb, var(--hose) 65%, var(--line));
}
#mob-tune-btn .tune-top { display: flex; align-items: center; gap: 3px; }
#mob-tune-btn .tune-px { font-size: 9.5px; line-height: 11px; color: var(--ink); font-variant-numeric: tabular-nums; }
#mob-tune-btn .m-lbl {
  display: inline-flex; align-items: center; gap: 3px;
  font-size: 9px; line-height: 11px; text-transform: uppercase; letter-spacing: .02em; color: var(--hose);
  white-space: nowrap;
}
#mob-tune-btn .caret {
  display: inline-block; width: 6px; height: 3px; background: currentColor;
  clip-path: polygon(0 0,6px 0,3px 3px);
}
#mob-tune-btn[aria-expanded=true] { border-color: var(--hose); background: color-mix(in srgb, var(--hose) 24%, #151821); box-shadow: 2px 2px 0 var(--hose); }
#mob-tune-btn[aria-expanded=true] .m-lbl { color: #fff; }
#mob-tune-btn[aria-expanded=true] .caret { transform: scaleY(-1); }

@media (max-width: 420px) {
  #mob-bar { gap: 3px; }
  #mob-mat { width: 49px; }
  #mob-tune-btn { width: 54px; }
  .mob-tool { padding-inline: 0; }
  .mob-tool .m-lbl { max-width: 100%; overflow: hidden; text-overflow: ellipsis; font-size: 8px; letter-spacing: 0; }
}

/* Utility header row floating right under #mob-bar in portrait, or beside it in landscape. */
body.simple.phone header {
  position: fixed;
  top: calc(env(safe-area-inset-top) + 56px);
  left: 8px; right: 8px;
  height: auto; padding: 0; border: 0;
  gap: 3px; flex-wrap: nowrap;
  z-index: 11;
  pointer-events: none;
}
body.simple.phone header .gap { flex: 1 1 0; min-width: 0; }
body.simple.phone header > :not(.gap) { pointer-events: auto; }
body.simple.phone header .ico { width: 26px; height: 26px; flex: none; background: #151821e6; }
body.simple.phone header .ico svg { width: 18px; height: 18px; }
body.simple.phone header .res-lbl {
  display: inline-flex; align-items: center;
  height: 26px; padding: 0 4px; margin-left: 1px;
  font-size: 9px; background: #0d0f14d9; border: 1px solid var(--line); border-right: 0;
}
body.simple.phone header .drop#res { margin-left: 0; }
body.simple.phone header .drop-btn { height: 26px; padding: 0 5px; gap: 4px; font-size: 9.5px; background: #151821e6; }
body.simple.phone #info {
  position: fixed; z-index: 25;
  right: 8px; top: calc(env(safe-area-inset-top) + 88px);
  width: min(340px, calc(100vw - 16px));
  max-height: calc(100dvh - 104px);
}

@media (orientation: landscape) {
  #mob-bar { right: auto; width: 382px; }
  body.simple.phone header {
    top: calc(env(safe-area-inset-top) + 12px);
    left: 396px; right: 8px;
    justify-content: flex-end;
    flex-wrap: nowrap;
  }
  body.simple.phone #info { top: calc(env(safe-area-inset-top) + 52px); }
}

/* Brush size, strength, temperature & direction popover panel. */
#mob-tune {
  position: fixed;
  top: calc(env(safe-area-inset-top) + 58px);
  right: 8px;
  z-index: 22;
  width: min(304px, calc(100vw - 16px));
}
#mob-tune[hidden] { display: none; }
#mob-tune .tune-row { display: flex; align-items: center; gap: 8px; margin-bottom: 9px; }
#mob-tune .tune-lbl { width: 54px; flex: none; font-size: 10px; text-transform: uppercase; letter-spacing: .04em; color: var(--dim); }
#mob-tune .tune-val { width: 76px; flex: none; text-align: right; font-size: 10.5px; color: var(--dim); font-variant-numeric: tabular-nums; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
#mob-tune .tune-off { opacity: .4; }
#mob-tune .dial-box { display: flex; flex-direction: column; align-items: center; gap: 4px; padding-top: 4px; border-top: 1px solid var(--line); }
#mob-tune .dial-head { width: 100%; display: flex; justify-content: space-between; font-size: 10px; text-transform: uppercase; letter-spacing: .04em; color: var(--dim); }
#mob-tune svg.dial { display: block; touch-action: none; cursor: pointer; }

@media (max-width: 390px) {
  #mob-bar { gap: 3px; }
  #mob-mat { width: 48px; }
  #mob-tune-btn { width: 52px; }
  .mob-tool .m-lbl { font-size: 8px; }
}

/* Scrollable materials picker list inside the unified modal. */
.mob-mat-list { display: flex; flex-direction: column; gap: 4px; }
.mob-mat-row {
  display: flex; align-items: center; gap: 10px;
  width: 100%; padding: 4px 8px 4px 4px;
  text-align: left; box-shadow: none;
  background: var(--bg); border: 1px solid var(--line);
}
.mob-mat-row.on { border-color: #fff; background: #222734; }
.mob-mat-row .sw {
  width: 38px; height: 38px; flex: none;
  background-image: var(--tile); background-size: 100% 100%;
  image-rendering: pixelated; border: 1px solid #4a5263;
}
.mob-mat-row .meta { display: flex; flex-direction: column; min-width: 0; flex: 1; }
.mob-mat-row .nm { text-transform: uppercase; letter-spacing: .04em; color: var(--ink); font-size: 12px; }
.mob-mat-row .fa { color: var(--dim); font-size: 10.5px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.mob-mat-row .tag {
  font-size: 9.5px; text-transform: uppercase; letter-spacing: .04em;
  color: var(--draw); border: 1px solid var(--draw); padding: 1px 4px; flex: none;
}
`;
  document.head.append(css);

  // Build Row 1: circle materials button, 4 labelled tools, brush/aim control button.
  const bar = document.createElement('div');
  bar.id = 'mob-bar';

  matBtn = document.createElement('button');
  matBtn.id = 'mob-mat';
  matBtn.type = 'button';
  matBtn.setAttribute('aria-label', 'material');
  const matLbl = document.createElement('span');
  matLbl.className = 'mat-lbl';
  matLbl.textContent = 'material';
  matBtn.append(matLbl);
  matBtn.onclick = () => { closeTune(); openMaterialsModal(); };
  bar.append(matBtn);

  const defs = [
    ['drop', 'hose', 'hose'],
    ['draw', 'fixed', 'fixed'],
    ['fall', 'fall', 'fall'],
    ['vessel', 'ring', 'ring'],
    ['growth', 'growth', 'growth'],
    ['blob', 'blob', 'blob'],
    ['spark', 'spark', 'spark'],
    ['erase', 'eraser', 'erase'],
  ];
  for (const [m, ico, lbl] of defs) {
    const b = document.createElement('button');
    b.id = `mob-${m}`;
    b.type = 'button';
    b.className = 'mob-tool';
    b.dataset.icon = ico;
    b.dataset.px = '20';
    b.setAttribute('aria-label', lbl);
    const s = document.createElement('span');
    s.className = 'm-lbl';
    s.textContent = lbl;
    b.append(s);
    b.onclick = () => {
      api.setMode(m);
      if (m === 'growth') { closeTune(); openGrowthModal(); }
      sync();
    };
    bar.append(b);
    toolBtns[m] = b;
  }

  tuneBtn = document.createElement('button');
  tuneBtn.id = 'mob-tune-btn';
  tuneBtn.type = 'button';
  tuneBtn.setAttribute('aria-expanded', 'false');
  tuneBtn.setAttribute('aria-label', 'size, strength, temperature and direction');
  const tTop = document.createElement('span');
  tTop.className = 'tune-top';
  tTop.append(icons.icon('dial', 18));
  tuneSizeBadge = document.createElement('span');
  tuneSizeBadge.className = 'tune-px';
  tuneSizeBadge.textContent = '8px';
  tTop.append(tuneSizeBadge);
  const tLbl = document.createElement('span');
  tLbl.className = 'm-lbl';
  tuneLabel = document.createTextNode('size/aim');
  const caret = document.createElement('i');
  caret.className = 'caret';
  tLbl.append(tuneLabel, caret);
  tuneBtn.append(tTop, tLbl);
  tuneBtn.onclick = (e) => {
    e.stopPropagation();
    if (api.brushState().mode === 'blob') {
      closeTune();
      modal.openModal({ id: 'mob-blob-options', title: 'Blob options', body: api.blobOptions() });
    } else {
      toggleTune();
    }
  };
  bar.append(tuneBtn);

  document.body.append(bar);
  icons.fill(bar);

  buildTunePanel();
  // Prevent zooming IN (double-tap and pinch-in), while still allowing pinch-OUT if Safari ever ends up zoomed in.
  document.addEventListener('gesturestart', (e) => {
    if ((window.visualViewport?.scale ?? 1) <= 1.01) e.preventDefault();
  }, { passive: false });
  document.addEventListener('gesturechange', (e) => {
    if (e.scale > 1) e.preventDefault();
  }, { passive: false });
  document.addEventListener('touchmove', (e) => {
    if (e.touches.length === 1 && e.target.closest?.('canvas')) e.preventDefault();
  }, { passive: false });
  let lastTap = 0;
  document.addEventListener('touchend', (e) => {
    if (e.touches.length > 0 || e.changedTouches.length > 1) return;
    if (e.target.closest?.('button, input, select, textarea, label, .jp-m-body')) return;
    const now = performance.now();
    if (now - lastTap < 350) e.preventDefault();
    lastTap = now;
  }, { passive: false });
  document.addEventListener('dblclick', (e) => e.preventDefault(), { passive: false });
  addEventListener('pointerdown', (e) => {
    if (tunePanel && !tunePanel.hidden && !tunePanel.contains(e.target) && !tuneBtn.contains(e.target)) closeTune();
  }, true);
}

function svgEl(name, attrs, parent) {
  const e = document.createElementNS(SVG, name);
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
  parent?.append(e);
  return e;
}

function buildTunePanel() {
  tunePanel = document.createElement('section');
  tunePanel.id = 'mob-tune';
  tunePanel.className = 'jp-modal';
  tunePanel.hidden = true;
  tunePanel.setAttribute('aria-label', 'size, strength and direction');

  const head = document.createElement('div');
  head.className = 'jp-m-head';
  const title = document.createElement('span');
  title.className = 'jp-m-title';
  title.textContent = 'size · strength · temp · aim';
  const close = document.createElement('button');
  close.type = 'button';
  close.className = 'jp-m-x';
  close.textContent = 'x';
  close.setAttribute('aria-label', 'close');
  close.onclick = closeTune;
  head.append(title, close);

  const body = document.createElement('div');
  body.className = 'jp-m-body';

  // Size slider
  const sRow = document.createElement('div');
  sRow.className = 'tune-row';
  const sLbl = document.createElement('span');
  sLbl.className = 'tune-lbl';
  sLbl.textContent = 'size';
  sizeSlider = document.createElement('div');
  sizeSlider.id = 'mob-size';
  sizeSlider.className = 'steps';
  sizeSlider.setAttribute('aria-label', 'brush size');
  sizeVal = document.createElement('span');
  sizeVal.className = 'tune-val';
  sRow.append(sLbl, sizeSlider, sizeVal);
  slider(sizeSlider);
  sizeSlider.oninput = () => { api.setBrushIndex(Number(sizeSlider.value)); syncTune(); };

  // Strength slider (hose pressure, 0..23)
  strRow = document.createElement('div');
  strRow.className = 'tune-row';
  const pLbl = document.createElement('span');
  pLbl.className = 'tune-lbl';
  pLbl.textContent = 'strength';
  strSlider = document.createElement('div');
  strSlider.id = 'mob-strength';
  strSlider.className = 'steps';
  strSlider.setAttribute('aria-label', 'hose strength');
  strVal = document.createElement('span');
  strVal.className = 'tune-val';
  strRow.append(pLbl, strSlider, strVal);
  slider(strSlider);
  strSlider.max = '23';
  strSlider.oninput = () => { api.setHoseLevel(Number(strSlider.value) / 23); syncTune(); };

  // Spawn temperature slider (synced with desktop #temp-s, with phase marks)
  tempRow = document.createElement('div');
  tempRow.className = 'tune-row';
  const tpLbl = document.createElement('span');
  tpLbl.className = 'tune-lbl';
  tpLbl.textContent = 'temp';
  tempSliderEl = document.createElement('div');
  tempSliderEl.id = 'mob-temp';
  tempSliderEl.className = 'steps';
  tempSliderEl.setAttribute('aria-label', 'spawn temperature');
  tempVal = document.createElement('span');
  tempVal.className = 'tune-val';
  tempRow.append(tpLbl, tempSliderEl, tempVal);
  slider(tempSliderEl);
  tempSliderEl.oninput = () => { api.setTempIndex(Number(tempSliderEl.value)); syncTune(); };

  // Direction circular drag dial
  dirWrap = document.createElement('div');
  dirWrap.className = 'dial-box';
  const dHead = document.createElement('div');
  dHead.className = 'dial-head';
  const dTitle = document.createElement('span');
  dTitle.textContent = 'direction · drag handle';
  dirVal = document.createElement('span');
  dirVal.id = 'mob-dir-val';
  dHead.append(dTitle, dirVal);

  dialSvg = svgEl('svg', { width: DIAL_C * 2, height: DIAL_C * 2, viewBox: `0 0 ${DIAL_C * 2} ${DIAL_C * 2}`, class: 'dial', id: 'mob-dial' });
  svgEl('circle', { cx: DIAL_C, cy: DIAL_C, r: DIAL_R, fill: '#0d0f14', stroke: '#3a4152', 'stroke-width': 2 }, dialSvg);
  for (let i = 0; i < 12; i++) {
    const a = (i / 12) * Math.PI * 2;
    const r0 = i % 3 === 0 ? DIAL_R - 7 : DIAL_R - 4;
    svgEl('line', {
      x1: (DIAL_C + Math.sin(a) * r0).toFixed(1),
      y1: (DIAL_C + Math.cos(a) * r0).toFixed(1),
      x2: (DIAL_C + Math.sin(a) * DIAL_R).toFixed(1),
      y2: (DIAL_C + Math.cos(a) * DIAL_R).toFixed(1),
      stroke: i % 3 === 0 ? '#7f8593' : '#2a2f3b',
      'stroke-width': i % 3 === 0 ? 1.5 : 1,
    }, dialSvg);
  }
  svgEl('circle', { cx: DIAL_C, cy: DIAL_C, r: 3, fill: '#7f8593' }, dialSvg);
  dialLine = svgEl('line', { x1: DIAL_C, y1: DIAL_C, x2: DIAL_C, y2: DIAL_C + DIAL_R, stroke: '#5cc8ff', 'stroke-width': 2.5 }, dialSvg);
  dialHead = svgEl('polygon', { points: '0,0 0,0 0,0', fill: '#5cc8ff' }, dialSvg);
  dialKnob = svgEl('circle', { id: 'mob-dial-handle', cx: DIAL_C, cy: DIAL_C + DIAL_R, r: 9, fill: '#ffd23f', stroke: '#0d0f14', 'stroke-width': 2 }, dialSvg);

  const pointFrom = (e) => {
    const r = dialSvg.getBoundingClientRect();
    const dx = e.clientX - (r.left + r.width / 2);
    const dy = e.clientY - (r.top + r.height / 2);
    if (Math.hypot(dx, dy) < 4) return;
    api.setHoseAim(Math.atan2(dx, dy));
    syncTune();
  };
  dialSvg.addEventListener('pointerdown', (e) => {
    dialSvg.setPointerCapture(e.pointerId);
    pointFrom(e);
    e.preventDefault();
  });
  dialSvg.addEventListener('pointermove', (e) => {
    if (dialSvg.hasPointerCapture(e.pointerId)) pointFrom(e);
  });

  dirWrap.append(dHead, dialSvg);
  body.append(sRow, strRow, tempRow, dirWrap);
  tunePanel.append(head, body);
  document.body.append(tunePanel);
}

function toggleTune() {
  if (!tunePanel) return;
  const open = tunePanel.hidden;
  tunePanel.hidden = !open;
  tuneBtn.setAttribute('aria-expanded', String(open));
  if (open) syncTune();
}

function closeTune() {
  if (!tunePanel || tunePanel.hidden) return;
  tunePanel.hidden = true;
  tuneBtn?.setAttribute('aria-expanded', 'false');
}

function syncTune() {
  if (!active || !tunePanel) return;
  const st = api.brushState();
  sizeSlider.max = String(st.maxIndex);
  sizeSlider.value = String(st.index);
  sizeVal.textContent = `${st.px} px`;

  const onHose = st.mode === 'drop';
  strRow.classList.toggle('tune-off', !onHose);
  dirWrap.classList.toggle('tune-off', !onHose);
  strSlider.value = String(Math.round(st.level * 23));
  strVal.textContent = `${Math.round(st.level * 100)}%`;

  const ts = api.tempState();
  tempRow.classList.toggle('tune-off', !ts.on);
  tempSliderEl.max = String(ts.max);
  tempSliderEl.marks = ts.marks;
  tempSliderEl.value = String(ts.index);
  tempVal.textContent = ts.label;
  tempVal.title = ts.label;

  const a = st.aim;
  const hx = DIAL_C + Math.sin(a) * DIAL_R;
  const hy = DIAL_C + Math.cos(a) * DIAL_R;
  dialLine.setAttribute('x2', hx.toFixed(1));
  dialLine.setAttribute('y2', hy.toFixed(1));
  // Small arrowhead tucked just inside the drag handle.
  const tipX = DIAL_C + Math.sin(a) * (DIAL_R - 11);
  const tipY = DIAL_C + Math.cos(a) * (DIAL_R - 11);
  const back = a + Math.PI;
  const p1x = tipX + Math.sin(back + 0.55) * 7, p1y = tipY + Math.cos(back + 0.55) * 7;
  const p2x = tipX + Math.sin(back - 0.55) * 7, p2y = tipY + Math.cos(back - 0.55) * 7;
  dialHead.setAttribute('points', `${tipX.toFixed(1)},${tipY.toFixed(1)} ${p1x.toFixed(1)},${p1y.toFixed(1)} ${p2x.toFixed(1)},${p2y.toFixed(1)}`);
  dialKnob.setAttribute('cx', hx.toFixed(1));
  dialKnob.setAttribute('cy', hy.toFixed(1));
  dirVal.textContent = `${Math.round((a * 180) / Math.PI)}°`;
}

function openGrowthModal() {
  const list = document.createElement('div');
  list.className = 'mob-mat-list';
  for (const choice of api.growthChoices()) {
    const row = document.createElement('button');
    row.type = 'button';
    row.className = choice.selected ? 'mob-mat-row on' : 'mob-mat-row';
    row.dataset.growth = String(choice.kind);
    const meta = document.createElement('span');
    meta.className = 'meta';
    const name = document.createElement('span');
    name.className = 'nm';
    name.textContent = choice.name;
    const description = document.createElement('span');
    description.className = 'fa';
    description.textContent = choice.description;
    meta.append(name, description);
    row.append(meta);
    row.onclick = () => { api.chooseGrowth(choice.kind); modal.closeModal(); };
    list.append(row);
  }
  modal.openModal({ id: 'mob-growth-modal', title: 'growth', body: list });
}

function openMaterialsModal() {
  const { mode, currentId, items } = api.materialsForModal();
  const list = document.createElement('div');
  list.className = 'mob-mat-list';
  for (const it of items) {
    const row = document.createElement('button');
    row.type = 'button';
    row.className = `mob-mat-row${it.id === currentId && mode !== 'erase' && mode !== 'spark' ? ' on' : ''}`;
    row.dataset.material = it.name;
    const sw = document.createElement('span');
    sw.className = 'sw';
    if (it.tileUrl) sw.style.setProperty('--tile', `url(${it.tileUrl})`);
    else sw.style.backgroundColor = it.colour;
    const meta = document.createElement('span');
    meta.className = 'meta';
    const nm = document.createElement('span');
    nm.className = 'nm';
    nm.textContent = it.short;
    const fa = document.createElement('span');
    fa.className = 'fa';
    fa.textContent = it.facts;
    meta.append(nm, fa);
    row.append(sw, meta);
    if (it.solid && mode !== 'draw' && mode !== 'fall') {
      const tag = document.createElement('span');
      tag.className = 'tag';
      tag.textContent = 'fixed';
      row.append(tag);
    }
    row.onclick = () => {
      api.pickMaterial(it.id);
      modal.closeModal();
      sync();
    };
    list.append(row);
  }
  modal.openModal({
    id: 'mob-mat-modal',
    title: mode === 'draw' ? 'materials · solids only' : 'materials',
    body: list,
    width: 'min(520px, calc(100vw - 24px))',
  });
}

export function sync() {
  if (!active || !api) return;
  const st = api.brushState();
  for (const [m, b] of Object.entries(toolBtns)) b.classList.toggle('on', m === st.mode);
  toolBtns.growth.hidden = !api.growthAvailable();
  toolBtns.blob.hidden = !api.blobAvailable();
  if (matBtn) {
    if (st.tileUrl) matBtn.style.setProperty('--tile', `url(${st.tileUrl})`);
    else matBtn.style.removeProperty('--tile');
    matBtn.style.backgroundColor = st.colour || 'var(--panel)';
    matBtn.setAttribute('aria-label', st.materialName ? `materials: ${st.materialName}` : 'materials');
  }
  const placingBlob = st.mode === 'blob';
  if (tuneBtn) tuneBtn.setAttribute('aria-label', placingBlob ? 'Blob options' : 'size, strength, temperature and direction');
  if (tuneLabel) tuneLabel.data = placingBlob ? 'blob options' : 'size/aim';
  if (tuneSizeBadge) tuneSizeBadge.hidden = placingBlob;
  if (placingBlob) closeTune();
  if (tuneSizeBadge) tuneSizeBadge.textContent = `${st.px}px`;
  if (tunePanel && !tunePanel.hidden) syncTune();
}

export const state = () => ({
  active,
  tuneOpen: !!tunePanel && !tunePanel.hidden,
  materialsOpen: !!document.getElementById('mob-mat-modal'),
});
