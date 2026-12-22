// The first-visit guide, three pages in one dialog: a reel of what the sandbox does, the controls, and eight scenes
// to load. The reel and the thumbnails are recorded from the sandbox itself by tools/promo/intro-reel.mjs and
// tools/promo/intro-thumbs.mjs; their files sit beside this one in intro/, so the hosted copy carries them along.

import { openModal, closeModal } from './modal.js';

const asset = (name) => new URL('./intro/' + name, import.meta.url).href;
// The scenes on page three, most interesting first; any the build leaves out of the presets is skipped.
const SCENES = ['@pegs', '@chamber', '@lagoon', '@mill', '@rotors', '@spillway', '@platforms', '@levels'];
const PAGES = ['What it does', 'Controls', 'Scenes'];

let styled = false;
function style() {
  if (styled) return;
  styled = true;
  const css = document.createElement('style');
  css.id = 'intro-css';
  css.textContent = `
#intro-card .jp-modal { width:min(760px,100%) }
#intro-card .jp-m-body { padding:14px 16px 16px; font:14px/1.45 system-ui,sans-serif; color:#cbd2df }
#intro-card .ip-reel { position:relative; background:#000; aspect-ratio:16/9 }
#intro-card video { display:block; width:100%; height:100%; image-rendering:pixelated }
#intro-card .ip-play { position:absolute; right:8px; bottom:8px; font:600 12px system-ui,sans-serif; height:28px; padding:0 10px; background:#0d0f14d9; border-color:#41516b; color:#dfe2e8 }
#intro-card ol { list-style:none; margin:10px 0 0; padding:0; display:grid; gap:2px }
#intro-card ol button { all:unset; box-sizing:border-box; display:grid; grid-template-columns:22px 1fr; gap:8px; width:100%; padding:5px 8px; cursor:pointer; color:#9aa3b3; border-left:3px solid transparent }
#intro-card ol button:hover { background:#212737 }
#intro-card ol button[aria-current=true] { color:#f6f7fb; border-left-color:var(--hot); background:#1c2130 }
#intro-card ol b { color:var(--dim); font-weight:600 }
#intro-card ol button[aria-current=true] b { color:var(--hot) }
#intro-card .ip-cols { display:grid; grid-template-columns:1fr 1fr; gap:14px 24px }
#intro-card h3 { margin:0 0 6px; font:600 12px system-ui,sans-serif; text-transform:uppercase; letter-spacing:.06em; color:var(--dim) }
#intro-card dl { margin:0; display:grid; grid-template-columns:auto 1fr; gap:6px 12px; align-items:center }
#intro-card dt { white-space:nowrap; color:var(--dim); font-size:13px }
#intro-card dd { margin:0 }
#intro-card kbd { display:inline-block; min-width:22px; height:22px; padding:0 5px; box-sizing:border-box; text-align:center; font:600 12px/20px system-ui,sans-serif; color:#f6f7fb; background:#202534; border:1px solid #4a5468; border-bottom-width:3px; vertical-align:middle }
#intro-card kbd.wide { min-width:44px }
#intro-card .ip-grid { display:grid; grid-template-columns:repeat(4,1fr); gap:10px }
#intro-card .ip-grid button { all:unset; box-sizing:border-box; cursor:pointer; display:flex; flex-direction:column; border:1px solid #2f3646; background:#0d0f14 }
#intro-card .ip-grid button:hover { border-color:#8b97ad }
#intro-card .ip-grid img { display:block; width:100%; height:auto; aspect-ratio:4/3; object-fit:cover }
#intro-card .ip-grid strong { display:block; padding:6px 8px 0; color:#f6f7fb; font-size:14px }
#intro-card .ip-grid span { display:block; padding:0 8px 8px; font-size:12px; color:#9aa3b3 }
#intro-card #intro-title:focus { outline:none }
#intro-card .ip-note { margin:12px 0 0; font-size:13px; color:var(--dim) }
#intro-card .jp-m-foot { gap:8px; align-items:center }
#intro-card .ip-step { margin-right:auto; font:13px system-ui,sans-serif; color:var(--dim) }
#intro-card .jp-m-foot button { font:600 14px system-ui,sans-serif; height:36px; padding:0 16px }
#intro-card .jp-m-foot button[hidden] { display:none }
#intro-card :is(ol button, .ip-grid button):focus-visible { outline:2px solid #ffce58; outline-offset:2px }
@media (max-width:640px) {
  #intro-card .jp-m-body { padding:10px }
  #intro-card .ip-cols { grid-template-columns:1fr }
  #intro-card .ip-grid { grid-template-columns:1fr 1fr; gap:8px }
  #intro-card .ip-grid span { display:none }
  #intro-card .jp-m-foot { flex-wrap:wrap; row-gap:6px }
  #intro-card .jp-m-chk { order:5; width:100% }
  #intro-card .jp-m-foot button { height:44px; padding:0 12px }
}
`;
  document.head.append(css);
}

const el = (tag, props = {}, ...kids) => {
  const e = Object.assign(document.createElement(tag), props);
  e.append(...kids);
  return e;
};
const keys = (...caps) => caps.flatMap((c, i) => [i ? ' ' : '', ['/', '+', 'to'].includes(c) ? ` ${c} ` : el('kbd', { textContent: c, className: c.length > 2 ? 'wide' : '' })]);
const list = (title, rows) => el('section', {}, el('h3', { textContent: title }),
  el('dl', {}, ...rows.flatMap(([k, v]) => [el('dt', {}, ...(typeof k === 'string' ? [k] : k)), el('dd', { textContent: v })])));

function reelPage() {
  const page = el('div');
  const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;
  const video = el('video', { muted: true, loop: true, playsInline: true, preload: 'auto', poster: asset('poster.webp'), autoplay: !reduce });
  video.setAttribute('aria-label', 'A recording of the sandbox: five short scenes');
  video.append(el('source', { src: asset('reel.mp4'), type: 'video/mp4' }));
  const play = el('button', { type: 'button', className: 'ip-play' });
  const label = () => { play.textContent = video.paused ? 'Play' : 'Pause'; };
  play.onclick = () => { if (video.paused) video.play().catch(() => {}); else video.pause(); };
  video.onplay = video.onpause = label;
  label();
  const items = el('ol');
  page.append(el('div', { className: 'ip-reel' }, video, play), items);
  fetch(asset('intro.json')).then((r) => r.json()).then(({ cues }) => {
    const buttons = cues.map((c, i) => {
      const b = el('button', { type: 'button' }, el('b', { textContent: String(i + 1) }), c.text);
      b.onclick = () => { video.currentTime = c.at + 0.05; if (video.paused) video.play().catch(() => {}); };
      items.append(el('li', {}, b));
      return b;
    });
    const mark = () => {
      let on = 0;
      cues.forEach((c, i) => { if (video.currentTime >= c.at) on = i; });
      buttons.forEach((b, i) => b.setAttribute('aria-current', String(i === on)));
    };
    video.ontimeupdate = mark;
    mark();
  }).catch(() => {});
  return { page, stop: () => video.pause(), start: () => { if (!reduce) video.play().catch(() => {}); } };
}

function controlsPage(phoneOn) {
  const mouse = list('Mouse', [
    ['Left drag', 'Use the tool: pour, draw or erase'],
    ['Right click', 'Material wheel'],
    ['Wheel', 'Brush size'],
    [keys('Shift', '+', 'drag'), 'Erase'],
    [keys('Alt', '+', 'drag'), 'Push'],
  ]);
  const keyboard = list('Keyboard', [
    [keys('Q'), 'Hose: pours the material'],
    [keys('B', '/', 'V'), 'Draw fixed / falling'],
    [keys('E'), 'Erase'],
    [keys('1', 'to', '0'), 'Pick a material; with Shift, the next ten'],
    [keys('W', 'S'), 'Hose pressure (or Up, Down)'],
    [keys('A', 'D'), 'Hose aim (or Left, Right)'],
    [keys('[', ']'), 'Colder, hotter'],
    [keys('Space'), 'Pause'],
    [keys('R'), 'Restart the scene'],
  ]);
  const touch = list('Touch', [
    ['Drag', 'Pour, draw or erase'],
    ['Top left swatch', 'Pick a material'],
    ['Top right', 'Size, strength, temperature and aim'],
  ]);
  const page = el('div', { className: 'ip-cols' });
  if (phoneOn) page.append(touch, el('div', {}, el('h3', { textContent: 'With a keyboard' }), el('p', { className: 'ip-note', textContent: 'The same keys as on a computer work here: Q hose, B draw, E erase, Space pause.' })));
  else page.append(el('div', {}, mouse, el('div', { style: 'height:14px' }), touch), keyboard);
  page.append(el('p', { className: 'ip-note', style: 'grid-column:1/-1', textContent: 'The question mark button in the top bar opens these again, with controller buttons.' }));
  return { page };
}

function scenesPage(presets, onLoad) {
  const byId = new Map(presets.map((p) => [p.id, p]));
  const grid = el('div', { className: 'ip-grid' });
  for (const id of SCENES) {
    const p = byId.get(id);
    if (!p) continue;
    const b = el('button', { type: 'button' },
      el('img', { src: asset(id.slice(1) + '.webp'), alt: '', loading: 'lazy', width: 400, height: 300 }),
      el('strong', { textContent: p.name }), el('span', { textContent: p.description }));
    b.dataset.scene = id;
    b.setAttribute('aria-label', 'Load ' + p.name + '. ' + p.description);
    b.onclick = () => { closeModal(); onLoad(id); };
    grid.append(b);
  }
  return { page: el('div', {}, grid) };
}

// Opens the guide at page `at` (0 to 2). `check` is the "Don't show again" box, built by the caller.
export function openGuide({ phoneOn, presets, onLoad, onClose, check, at = 0 }) {
  style();
  const pages = [reelPage(), controlsPage(phoneOn), scenesPage(presets, onLoad)];
  const body = el('div');
  let page = -1;
  const dialog = openModal({
    id: 'intro-card',
    title: PAGES[0],
    body,
    actions: [
      { label: 'Back', onClick: () => { go(page - 1); return true; } },
      { label: 'Next', onClick: () => { go(page + 1); return true; } },
      { label: 'Start', primary: true },
    ],
    onClose: () => { pages[0].stop(); onClose?.(); },
  });
  const box = dialog.querySelector('.jp-modal');
  const title = dialog.querySelector('.jp-m-title');
  title.id = 'intro-title';
  box.removeAttribute('aria-label');
  box.setAttribute('aria-labelledby', 'intro-title');
  title.tabIndex = -1;
  const foot = dialog.querySelector('.jp-m-foot');
  const [back, next] = foot.querySelectorAll('button');
  const step = el('span', { className: 'ip-step' });
  step.setAttribute('aria-live', 'polite');
  foot.prepend(check, step);
  function go(n) {
    if (n < 0 || n >= pages.length || n === page) return;
    const moved = page >= 0;
    if (page === 0) pages[0].stop();
    page = n;
    body.replaceChildren(pages[n].page);
    if (n === 0) pages[0].start();
    title.textContent = PAGES[n];
    step.textContent = `${n + 1} of ${pages.length}`;
    back.hidden = n === 0;
    next.hidden = n === pages.length - 1;
    // Focus follows the move: to the new page's title, so a screen reader reads where it is and Tab carries on in.
    if (moved) title.focus({ preventScroll: true });
  }
  go(at);
  return dialog;
}
