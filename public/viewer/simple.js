// Uploadable simple viewer mode (?full restores the full developer interface).
// Hides developer controls via body.simple CSS, adds the quality label and the three backdrop buttons
// (hall, mountain, forest), and switches the canvas to full-bleed viewport cover with no painted margins.

export const ON = !new URLSearchParams(location.search).has('full');
export const BACKDROPS = ['hall', 'mountain', 'forest'];
export const MODES = ['drop', 'draw', 'fall', 'vessel', 'growth', 'spark', 'erase'];

const $ = (id) => document.getElementById(id);

export function setup() {
  if (!ON) return;
  document.body.classList.add('simple');
  const css = document.createElement('style');
  css.id = 'simple-css';
  css.textContent = `
/* Hide full-viewer-only chrome in simple mode; code stays intact for ?full. */
body.simple #scl,
body.simple #smooth,
body.simple #scn,
body.simple #bkd,
body.simple #ctl,
body.simple footer,
body.simple #map-temp,
body.simple #map-pressure,
body.simple #hdr,
body.simple #m-heat,
body.simple #m-gun,
body.simple #gun-keys,
body.simple #shape-set,
body.simple #mat-all,
body.simple #palette .ed,
body.simple #ed-win,
body.simple #info .start-row { display: none !important; }

/* Quality label attached cleanly beside the dropdown, legible on any backdrop. */
.res-lbl {
  display: inline-flex; align-items: center;
  height: 34px; box-sizing: border-box;
  padding: 0 8px; margin-left: 8px;
  background: #0d0f14cc; border: 1px solid var(--line); border-right: 0;
  color: var(--dim); text-transform: uppercase; letter-spacing: .04em;
}
body.simple header .drop#res { margin-left: 0; }

/* Three backdrop buttons: hall, mountain, forest. */
#bkd-btns { display: inline-flex; gap: 0; margin-left: 8px; }
#bkd-btns[hidden] { display: none; }
#bkd-btns button { height: 34px; padding: 0 10px; text-transform: uppercase; letter-spacing: .04em; margin-left: -1px; }
#bkd-btns button:first-child { margin-left: 0; }
#bkd-btns button.on { background: color-mix(in srgb, var(--hose) 22%, var(--panel)); border-color: var(--hose); color: #fff; position: relative; z-index: 1; }
#bkd-btns button:not(:disabled):hover { z-index: 2; }

/* Canvas fills the entire viewport with no painted margins (desktop and phone). */
body.simple #panes {
  position: fixed;
  inset: 0;
  width: 100vw;
  height: 100dvh;
  max-height: none;
  aspect-ratio: auto;
  overflow: hidden;
  display: flex;
  align-items: flex-end;
  justify-content: center;
  background: var(--bg);
}
body.simple .pane { flex: none; margin: 0; }
body.simple .pane canvas:not(.over) { outline: 0; }

/* Four tool buttons on desktop with icon + terse label: hose, fixed, fall, erase. */
body.simple:not(.phone) #tools .modes button {
  height: 48px;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 2px;
  padding: 2px 0;
}
body.simple #tools .modes .m-lbl {
  display: block;
  font-size: 8.5px;
  line-height: 11px;
  text-transform: uppercase;
  letter-spacing: .02em;
  color: var(--dim);
}
body.simple:not(.phone) #tools .modes button[data-key]::after { top: -1px; right: -1px; bottom: auto; }
body.simple #tools .modes button.on .m-lbl { color: var(--ink); }
`;
  document.head.append(css);
  // Swap draw icon to fixed-wall masonry and size all 4 tool icons cleanly for icon+label buttons.
  const drawBtn = $('m-draw');
  if (drawBtn) {
    drawBtn.dataset.icon = 'fixed';
    drawBtn.title = 'draw fixed (B): draw solid material in place';
    drawBtn.setAttribute('aria-label', 'draw fixed');
  }
  for (const id of ['m-drop', 'm-draw', 'm-fall', 'm-vessel', 'm-growth', 'm-spark', 'm-erase']) {
    const b = $(id);
    if (b) b.dataset.px = '22';
  }
  // Hide the "start with" heading + select inside #info in simple mode.
  const startSel = $('start');
  if (startSel) {
    startSel.classList.add('start-row');
    if (startSel.previousElementSibling?.tagName === 'H2') startSel.previousElementSibling.classList.add('start-row');
  }
}

export function mountQualityLabel() {
  if (!ON) return;
  const res = $('res');
  if (!res || $('res-lbl')) return;
  const lbl = document.createElement('span');
  lbl.id = 'res-lbl';
  lbl.className = 'res-lbl';
  lbl.textContent = 'quality';
  res.before(lbl);
}

export function mountBackdrops(current, pick) {
  if (!ON) return { show() {}, setHidden() {} };
  const bkd = $('bkd');
  const group = document.createElement('div');
  group.id = 'bkd-btns';
  group.setAttribute('role', 'group');
  group.setAttribute('aria-label', 'backdrop');
  const btns = BACKDROPS.map((name) => {
    const b = document.createElement('button');
    b.type = 'button';
    b.dataset.value = name;
    b.textContent = name;
    b.title = `${name} backdrop`;
    b.onclick = () => pick(name);
    group.append(b);
    return b;
  });
  bkd.after(group);
  const show = (name) => {
    for (const b of btns) {
      const on = b.dataset.value === name;
      b.classList.toggle('on', on);
      b.setAttribute('aria-pressed', String(on));
    }
  };
  show(current);
  return {
    show,
    setHidden(h) { group.hidden = h; },
  };
}

// Unzoomed layout viewport dimensions (avoids shrinking to the visual zoom window on iOS Safari).
export function viewport() {
  return [
    document.documentElement.clientWidth || window.innerWidth || 400,
    document.documentElement.clientHeight || window.innerHeight || 220,
  ];
}

// Viewport-clamped bounding box for the controller cursor when the canvas overflows the viewport.
export function visibleBox(canvas) {
  const r = canvas?.getBoundingClientRect();
  if (!r) return null;
  if (!ON) return r;
  const [vw, vh] = viewport();
  const left = Math.max(0, r.left), top = Math.max(0, r.top);
  const right = Math.min(vw, r.right), bottom = Math.min(vh, r.bottom);
  return { left, top, right, bottom, width: Math.max(1, right - left), height: Math.max(1, bottom - top) };
}

// Target inner sandbox size in play pixels matching the layout viewport aspect ratio for a given play-cell budget
// (88,000 on desktop like the classic 400 x 220 sandbox; ~48,000 on phones), accounting for the 4-px rock walls.
export function sandboxSize(vw, vh, area = 400 * 220) {
  if (vw == null || vh == null) [vw, vh] = viewport();
  const aspect = Math.max(0.35, Math.min(3.5, (vw || 400) / Math.max(1, vh || 220)));
  const totArea = area + 12 * Math.sqrt(area);
  const totW = Math.sqrt(totArea * aspect);
  const totH = Math.sqrt(totArea / aspect);
  const even = (v) => Math.max(120, Math.min(720, Math.round(v / 2) * 2));
  return [even(totW - 8), even(totH - 4)];
}
