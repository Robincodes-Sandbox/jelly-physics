// Mobile 3-step guided onboarding tour: spotlight + animated upward arrow + looping pixel GIF modal
// pointing in turn to (1) material button, (2) tools bar, and (3) brush/aim options.

const STEPS = [
  {
    id: 'material',
    title: '1 / 3 · material',
    targets: ['#mob-mat'],
    gif: new URL('./tour-material.gif', import.meta.url).href,
    alt: 'Animation showing the material button opening a list of materials and pouring lava',
    text: 'Tap here to pick from 30 materials — water, sand, lava, jelly, fire, wood, steel and more. Liquids and powders spray from the hose; solids draw walls.',
  },
  {
    id: 'tools',
    title: '2 / 3 · tools',
    targets: ['#mob-drop', '#mob-draw', '#mob-fall', '#mob-erase'],
    gif: new URL('./tour-tools.gif', import.meta.url).href,
    alt: 'Animation demonstrating the hose, fixed wall, falling block, and erase tools',
    text: 'Choose how to place material: HOSE sprays a stream, FIXED draws solid walls in place, FALL drops falling blocks or piles, and ERASE wipes clean.',
  },
  {
    id: 'brush',
    title: '3 / 3 · brush & aim',
    targets: ['#mob-tune-btn'],
    gif: new URL('./tour-brush.gif', import.meta.url).href,
    alt: 'Animation adjusting brush size, strength, temperature and aiming the direction dial',
    text: 'Tap SIZE/AIM to change brush width, spray strength and temperature (freeze or boil), and drag the circle handle to aim your spray.',
  },
];

let styled = false;
let root = null;
let stepIdx = 0;
let onResize = null;
let onKey = null;

function ensureStyle() {
  if (styled) return;
  styled = true;
  const css = document.createElement('style');
  css.id = 'mob-tour-css';
  css.textContent = `
#mob-tour {
  position: fixed; inset: 0; z-index: 34;
  pointer-events: auto;
  touch-action: manipulation;
}
#mob-tour-spot {
  position: fixed;
  border: 2px solid var(--draw);
  box-shadow: 0 0 0 9999px rgba(5, 6, 10, 0.74), 0 0 0 4px rgba(255, 210, 63, 0.28);
  pointer-events: none;
  box-sizing: border-box;
  transition: left 140ms ease, top 140ms ease, width 140ms ease, height 140ms ease;
}
#mob-tour-arrow {
  position: fixed;
  width: 28px; height: 24px;
  margin-left: -14px;
  pointer-events: none;
  animation: tour-bob 850ms ease-in-out infinite;
  filter: drop-shadow(0 2px 0 #000);
}
@keyframes tour-bob {
  0%, 100% { transform: translateY(0); }
  50% { transform: translateY(4px); }
}
@media (prefers-reduced-motion: reduce) {
  #mob-tour-arrow { animation: none; }
}
#mob-tour-card {
  position: fixed;
  width: min(336px, calc(100vw - 16px));
  border: 2px solid var(--draw);
  box-shadow: 4px 4px 0 #000;
  z-index: 2;
}
#mob-tour-card .jp-m-title { color: var(--draw); }
#mob-tour-card .tour-gif-wrap {
  background: var(--bg);
  border: 1px solid var(--line);
  margin-bottom: 8px;
  overflow: hidden;
  display: flex; align-items: center; justify-content: center;
}
#mob-tour-card .tour-gif {
  display: block;
  width: 100%; height: auto;
  max-height: min(168px, 34dvh);
  object-fit: contain;
  image-rendering: pixelated;
}
#mob-tour-card .tour-text {
  margin: 0;
  font-size: 11.5px; line-height: 1.45;
  color: var(--ink);
}
#mob-tour-card .tour-dots {
  display: flex; align-items: center; gap: 5px;
  margin-top: 8px;
}
#mob-tour-card .tour-dot {
  width: 10px; height: 6px;
  background: var(--line);
  border: 1px solid #000;
}
#mob-tour-card .tour-dot.on { background: var(--draw); }
@media (orientation: landscape) and (max-height: 460px) {
  #mob-tour-card { width: min(440px, calc(100vw - 16px)); }
  #mob-tour-card .tour-body-grid {
    display: grid; grid-template-columns: 184px 1fr; gap: 10px; align-items: center;
  }
  #mob-tour-card .tour-gif-wrap { margin-bottom: 0; }
  #mob-tour-card .tour-gif { max-height: 112px; }
}
`;
  document.head.append(css);
}

function unionRect(selectors) {
  let l = Infinity, t = Infinity, r = -Infinity, b = -Infinity;
  for (const sel of selectors) {
    const el = document.querySelector(sel);
    if (!el) continue;
    const rc = el.getBoundingClientRect();
    if (rc.width <= 0 || rc.height <= 0) continue;
    l = Math.min(l, rc.left);
    t = Math.min(t, rc.top);
    r = Math.max(r, rc.right);
    b = Math.max(b, rc.bottom);
  }
  if (!Number.isFinite(l)) return { left: 8, top: 8, right: 64, bottom: 52, width: 56, height: 44 };
  return { left: l, top: t, right: r, bottom: b, width: r - l, height: b - t };
}

export function closeTour() {
  if (!root) return;
  root.remove();
  root = null;
  if (onResize) { removeEventListener('resize', onResize); onResize = null; }
  if (onKey) { removeEventListener('keydown', onKey, true); onKey = null; }
}

export function isTourOpen() { return root !== null; }
export function tourState() {
  return { open: !!root, step: root ? stepIdx : -1, id: root ? STEPS[stepIdx].id : '', count: STEPS.length };
}

export function openTour({ getHide, setHide } = {}) {
  ensureStyle();
  closeTour();
  stepIdx = 0;

  // Preload all 3 GIFs so stepping is instant.
  for (const s of STEPS) { const im = new Image(); im.src = s.gif; }

  root = document.createElement('div');
  root.id = 'mob-tour';

  const spot = document.createElement('div');
  spot.id = 'mob-tour-spot';

  const arrow = document.createElement('div');
  arrow.id = 'mob-tour-arrow';
  arrow.setAttribute('aria-hidden', 'true');
  arrow.innerHTML = `<svg viewBox="0 0 28 24" width="28" height="24"><path d="M14 1 L26 13 L19 13 L19 23 L9 23 L9 13 L2 13 Z" fill="#ffd23f" stroke="#000" stroke-width="2" stroke-linejoin="miter"/></svg>`;

  const card = document.createElement('div');
  card.id = 'mob-tour-card';
  card.className = 'jp-modal';
  card.setAttribute('role', 'dialog');
  card.setAttribute('aria-modal', 'true');

  const head = document.createElement('div');
  head.className = 'jp-m-head';
  const titleEl = document.createElement('span');
  titleEl.className = 'jp-m-title';
  const closeBtn = document.createElement('button');
  closeBtn.type = 'button';
  closeBtn.className = 'jp-m-x';
  closeBtn.textContent = 'x';
  closeBtn.setAttribute('aria-label', 'skip tour');
  closeBtn.onclick = closeTour;
  head.append(titleEl, closeBtn);

  const body = document.createElement('div');
  body.className = 'jp-m-body';
  const grid = document.createElement('div');
  grid.className = 'tour-body-grid';
  const gifWrap = document.createElement('div');
  gifWrap.className = 'tour-gif-wrap';
  const gifEl = document.createElement('img');
  gifEl.className = 'tour-gif';
  gifEl.width = 320;
  gifEl.height = 160;
  gifWrap.append(gifEl);
  const textWrap = document.createElement('div');
  const textEl = document.createElement('p');
  textEl.className = 'tour-text';
  const dotsEl = document.createElement('div');
  dotsEl.className = 'tour-dots';
  const dots = STEPS.map(() => {
    const d = document.createElement('span');
    d.className = 'tour-dot';
    dotsEl.append(d);
    return d;
  });
  textWrap.append(textEl, dotsEl);
  grid.append(gifWrap, textWrap);
  body.append(grid);

  const foot = document.createElement('div');
  foot.className = 'jp-m-foot';
  const chkWrap = document.createElement('label');
  chkWrap.className = 'jp-m-chk';
  const chk = document.createElement('input');
  chk.id = 'tour-dont-show';
  chk.type = 'checkbox';
  chk.checked = !!getHide?.();
  chk.onchange = () => setHide?.(chk.checked);
  chkWrap.append(chk, "don't show again");

  const backBtn = document.createElement('button');
  backBtn.type = 'button';
  backBtn.className = 'tour-back';
  backBtn.textContent = 'back';
  backBtn.onclick = () => { if (stepIdx > 0) { stepIdx--; render(); } };

  const nextBtn = document.createElement('button');
  nextBtn.type = 'button';
  nextBtn.className = 'jp-m-ok tour-next';
  nextBtn.onclick = () => {
    if (stepIdx < STEPS.length - 1) { stepIdx++; render(); }
    else closeTour();
  };

  foot.append(chkWrap, backBtn, nextBtn);
  card.append(head, body, foot);
  root.append(spot, arrow, card);
  document.body.append(root);

  function position() {
    if (!root) return;
    const step = STEPS[stepIdx];
    const r = unionRect(step.targets);
    const pad = 4;
    const sl = Math.max(2, r.left - pad);
    const st = Math.max(2, r.top - pad);
    const sw = r.width + pad * 2;
    const sh = r.height + pad * 2;
    spot.style.left = `${sl}px`;
    spot.style.top = `${st}px`;
    spot.style.width = `${sw}px`;
    spot.style.height = `${sh}px`;

    const vw = document.documentElement.clientWidth || window.innerWidth;
    const vh = document.documentElement.clientHeight || window.innerHeight;
    const cx = Math.max(22, Math.min(vw - 22, r.left + r.width / 2));
    const arrowTop = st + sh + 4;
    arrow.style.left = `${cx}px`;
    arrow.style.top = `${arrowTop}px`;

    const cardTop = arrowTop + 26;
    card.style.top = `${cardTop}px`;
    card.style.maxHeight = `${Math.max(160, vh - cardTop - 10)}px`;
    const cw = card.offsetWidth || Math.min(336, vw - 16);
    const left = Math.max(8, Math.min(vw - cw - 8, cx - cw / 2));
    card.style.left = `${left}px`;
  }

  function render() {
    const step = STEPS[stepIdx];
    titleEl.textContent = step.title;
    card.setAttribute('aria-label', step.title);
    gifEl.src = step.gif;
    gifEl.alt = step.alt;
    textEl.textContent = step.text;
    dots.forEach((d, i) => d.classList.toggle('on', i === stepIdx));
    backBtn.hidden = stepIdx === 0;
    nextBtn.textContent = stepIdx < STEPS.length - 1 ? 'next' : 'got it';
    position();
  }

  onResize = () => position();
  onKey = (e) => {
    if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); closeTour(); }
    else if (e.key === 'Enter' || e.key === 'ArrowRight') { e.preventDefault(); e.stopPropagation(); nextBtn.click(); }
    else if (e.key === 'ArrowLeft' && stepIdx > 0) { e.preventDefault(); e.stopPropagation(); backBtn.click(); }
  };
  addEventListener('resize', onResize);
  addEventListener('keydown', onKey, true);

  render();
  // Reposition on the next frame once layout & fonts settle.
  requestAnimationFrame(position);
}
