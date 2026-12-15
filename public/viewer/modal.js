// Unified pixel-style modal format for desktop and phone, including the scene guide on load.
// Every new dialog (confirm, intro/help, phone material picker, stuck restart) shares the same sharp frame.

import { enabled } from './flags.js';
import * as icons from './icons.js';
import * as tour from './tour.js';
export { tourState } from './tour.js';

let current = null;
let styled = false;

function ensureStyle() {
  if (styled) return;
  styled = true;
  const css = document.createElement('style');
  css.id = 'modal-css';
  css.textContent = `
.jp-m-bg {
  position: fixed; inset: 0; z-index: 32;
  background: #05060ab3;
  display: grid; place-items: center;
  padding: 12px; box-sizing: border-box;
}
.jp-modal {
  background: var(--panel);
  border: 1px solid var(--ink);
  box-shadow: 4px 4px 0 #000;
  color: var(--ink);
  font: 12px/1.45 ui-monospace, Menlo, monospace;
  width: min(380px, calc(100vw - 24px));
  max-height: calc(100dvh - 24px);
  display: flex; flex-direction: column;
  box-sizing: border-box;
}
.jp-modal[hidden], #intro-card[hidden] { display: none !important; }
.jp-m-head {
  display: flex; align-items: center; justify-content: space-between; gap: 8px;
  padding: 6px 10px;
  background: var(--bg);
  border-bottom: 1px solid var(--line);
  flex: none;
}
.jp-m-title {
  font-size: 10px; text-transform: uppercase; letter-spacing: .08em; color: var(--dim);
}
.jp-m-x {
  width: 22px; height: 22px; padding: 0;
  display: grid; place-items: center;
  box-shadow: none; font-size: 11px; line-height: 1;
}
.jp-m-body {
  padding: 12px;
  overflow-y: auto;
  touch-action: pan-y;
  flex: 1 1 auto;
  min-height: 0;
}
.jp-m-foot {
  display: flex; align-items: center; justify-content: flex-end; gap: 8px; flex-wrap: wrap;
  padding: 8px 12px;
  border-top: 1px solid var(--line);
  flex: none;
}
.jp-m-chk {
  margin-right: auto;
  display: inline-flex; align-items: center; gap: 6px;
  font-size: 11px; color: var(--dim); cursor: pointer; user-select: none;
}
.jp-m-chk input { margin: 0; accent-color: var(--hot); cursor: pointer; }
.jp-m-ok { background: var(--hot); color: var(--bg); border-color: var(--hot); }

#intro-btn { color:var(--hot); height:32px; border-color:#776438; font-weight:600 }
body.phone #intro-btn { height:26px; padding:0 5px; font-size:11px }
#intro-card { background:#05080fc7 }
#intro-card .jp-modal { width:min(628px,100%); border-color:#57606e; background:#151821; box-shadow:0 12px 50px #0009 }
#intro-card .jp-m-head { padding:12px 16px; border-top:3px solid var(--hot) }
#intro-card .jp-m-title { font:bold 21px/1.2 system-ui,sans-serif; letter-spacing:-.02em; text-transform:none; color:var(--ink) }
#intro-card .jp-m-x { width:34px; height:34px; font-size:16px }
#intro-card .jp-m-body { padding:0; overscroll-behavior:contain }
#intro-card .scene-row {
  display:grid; grid-template-columns:86px 1fr auto; align-items:center; gap:14px;
  padding:7px 16px; font:14px/1.3 system-ui,sans-serif; color:#abb6c7;
}
#intro-card .scene-row + .scene-row { border-top:1px solid var(--line) }
#intro-card .scene-row:is(:hover,:focus-within) { background:#212737 }
#intro-card img { display:block; width:100%; height:47px; object-fit:cover }
#intro-card strong { display:block; color:#f6f7fb; font-size:15px; margin-bottom:2px }
#intro-card .scene-row button { background:#202938; border-color:#41516b; color:#bce4ff; font:600 13px system-ui,sans-serif; min-height:36px; padding:0 14px; box-shadow:none }
#intro-card .scene-row button:hover { background:#314564 }
#intro-card :focus-visible { outline:2px solid #ffce58; outline-offset:2px }
#intro-card .jp-m-foot { background:var(--bg); padding:11px 16px }
#intro-card .jp-m-chk { font:14px system-ui,sans-serif; color:#cbd2df; gap:8px }
#intro-card input { width:17px; height:17px }
#intro-card .jp-m-ok { font:600 14px system-ui,sans-serif; height:36px; padding:0 18px }
@media(max-width:600px), (max-height:760px) {
  #intro-card { padding:8px }
  #intro-card .jp-m-head,#intro-card .jp-m-foot { padding:8px 10px }
  #intro-card .jp-m-title { font-size:18px }
  #intro-card .scene-row { grid-template-columns:56px 1fr auto; gap:9px; font-size:12px; padding:7px 10px }
  #intro-card strong { font-size:14px }
  #intro-card .scene-row button { min-height:44px; padding:0 10px }
  #intro-card img { height:44px }
}
@media(max-width:355px) {
  #intro-card .scene-row { grid-template-columns:1fr auto }
  #intro-card img { display:none }
}
body.simple #hint-win { display: none !important; }
.intro-sec { display: flex; flex-direction: column; gap: 6px; }
.intro-sec + .intro-sec { margin-top: 10px; padding-top: 8px; border-top: 1px solid var(--line); }
.intro-h { font-size: 10px; text-transform: uppercase; letter-spacing: .06em; color: var(--dim); }
.intro-keys { display: grid; grid-template-columns: 50px 1fr; gap: 6px 10px; align-items: center; }
.intro-keys .pad { display: grid; grid-template-columns: repeat(3, 14px); grid-template-rows: repeat(2, 14px); gap: 2px; }
.intro-keys .cap { border: 1px solid currentColor; background: var(--bg); position: relative; box-shadow: 1px 1px 0 #000; }
.intro-keys .cap::before { content: ""; position: absolute; left: 50%; top: 50%; width: 0; height: 0; border: 3px solid transparent; transform: translate(-50%, -50%); }
.intro-keys .cap[data-k=ArrowUp]::before { border-bottom: 4px solid currentColor; border-top: 0; margin-top: -1px; }
.intro-keys .cap[data-k=ArrowDown]::before { border-top: 4px solid currentColor; border-bottom: 0; margin-top: 1px; }
.intro-keys .cap[data-k=ArrowLeft]::before { border-right: 4px solid currentColor; border-left: 0; }
.intro-keys .cap[data-k=ArrowRight]::before { border-left: 4px solid currentColor; border-right: 0; }
.intro-keys .v { color: var(--hose); }
.intro-keys .d { color: var(--draw); }
.intro-keys .w { color: var(--erase); }
.intro-keys .cap.down { background: currentColor; }
.intro-keys .cap.down::before { filter: brightness(0); }
.intro-keys .alt { font-size: 10px; color: var(--dim); }
.intro-grid { display: grid; grid-template-columns: auto 1fr; gap: 2px 10px; font-size: 11px; }
.intro-grid dt { color: var(--ink); white-space: nowrap; }
.intro-grid dd { margin: 0; color: var(--dim); }
#help-btn[aria-pressed=true] { color: var(--bg); background: var(--ink); border-color: var(--ink); }
`;
  document.head.append(css);
}

export function openModal({ id = '', title = '', body, actions = [], width = '', dismissible = true, onClose = null }) {
  ensureStyle();
  closeModal();
  const bg = document.createElement('div');
  bg.className = 'jp-m-bg';
  if (id) bg.id = id;
  const box = document.createElement('div');
  box.className = 'jp-modal';
  box.setAttribute('role', 'dialog');
  box.setAttribute('aria-modal', 'true');
  if (title) box.setAttribute('aria-label', title);
  if (width) box.style.width = width;

  if (title || dismissible) {
    const head = document.createElement('div');
    head.className = 'jp-m-head';
    const t = document.createElement('span');
    t.className = 'jp-m-title';
    t.textContent = title;
    head.append(t);
    if (dismissible) {
      const x = document.createElement('button');
      x.type = 'button';
      x.className = 'jp-m-x';
      x.textContent = 'x';
      x.setAttribute('aria-label', 'close');
      x.onclick = () => closeModal();
      head.append(x);
    }
    box.append(head);
  }

  const bodyEl = document.createElement('div');
  bodyEl.className = 'jp-m-body';
  if (typeof body === 'string') bodyEl.textContent = body;
  else if (body) bodyEl.append(body);
  box.append(bodyEl);

  let primaryBtn = null;
  if (actions.length) {
    const foot = document.createElement('div');
    foot.className = 'jp-m-foot';
    for (const act of actions) {
      const b = document.createElement('button');
      b.type = 'button';
      b.textContent = act.label;
      if (act.primary) { b.className = 'jp-m-ok'; primaryBtn = b; }
      b.onclick = () => {
        const keep = act.onClick?.();
        if (keep !== true) closeModal();
      };
      foot.append(b);
    }
    box.append(foot);
  }

  bg.append(box);
  bg.onclick = (e) => { if (dismissible && e.target === bg) closeModal(); };

  const onKey = (e) => {
    if (e.key === 'Escape' && dismissible) { e.preventDefault(); e.stopPropagation(); closeModal(); }
    else if (e.key === 'Tab') {
      const stops = [...box.querySelectorAll('button, input, select, textarea, a[href], [tabindex]')]
        .filter(el => !el.disabled && el.tabIndex >= 0 && el.getClientRects().length);
      const first = stops[0], last = stops.at(-1);
      if (!box.contains(document.activeElement) || document.activeElement === (e.shiftKey ? first : last)) {
        e.preventDefault();
        (e.shiftKey ? last : first)?.focus();
      }
      e.stopPropagation();
    } else {
      e.stopPropagation();
      if (e.key === 'Enter' && primaryBtn && !e.target.closest?.('button,a,select,textarea')) {
        e.preventDefault();
        primaryBtn.click();
      }
    }
  };
  addEventListener('keydown', onKey, true);
  document.body.append(bg);
  (primaryBtn ?? box.querySelector('button'))?.focus();
  current = { bg, onKey, onClose, primaryBtn, dismissible };
  return bg;
}

export function closeModal() {
  if (!current) return;
  const c = current;
  current = null;
  removeEventListener('keydown', c.onKey, true);
  c.bg.remove();
  c.onClose?.();
}

export const isModalOpen = () => current !== null;

export function answerModal(ok) {
  if (!current) return;
  if (ok && current.primaryBtn) current.primaryBtn.click();
  else if (current.dismissible) closeModal();
}

function controlsContent(phoneMode) {
  const wrap = document.createElement('div');
  if (phoneMode) {
    wrap.innerHTML = `
      <div class="intro-sec">
        <div class="intro-h">touch</div>
        <dl class="intro-grid">
          <dt>drag</dt><dd>pour, draw or erase</dd>
          <dt>material</dt><dd>top-left swatch picks any material</dd>
          <dt>size/aim</dt><dd>top-right opens size, strength, temp &amp; direction</dd>
        </dl>
      </div>
      <div class="intro-sec">
        <div class="intro-h">controller</div>
        <dl class="intro-grid">
          <dt>L / R stick</dt><dd>move cursor / aim hose</dd>
          <dt>d-pad</dt><dd>pressure and brush size</dd>
          <dt>RT / LT</dt><dd>pour or draw / erase</dd>
          <dt>RB held</dt><dd>material wheel</dd>
          <dt>A / B / X</dt><dd>next tool / erase / pause</dd>
          <dt>Start</dt><dd>menu</dd>
        </dl>
      </div>`;
    return wrap;
  }
  wrap.innerHTML = `
    <div class="intro-sec">
      <div class="intro-h">keyboard &amp; mouse</div>
      <div class="intro-keys">
        <div class="pad">
          <span></span><span class="cap v" data-k="ArrowUp"></span><span></span>
          <span class="cap d" data-k="ArrowLeft"></span><span class="cap v" data-k="ArrowDown"></span><span class="cap d" data-k="ArrowRight"></span>
        </div>
        <div>
          <div class="v">velocity &middot; W S or &uarr; &darr;</div>
          <div class="d">direction &middot; A D or &larr; &rarr;</div>
        </div>
        <div class="w intro-wheel" style="justify-self:center"></div>
        <div class="w">mouse wheel &middot; brush size</div>
      </div>
      <dl class="intro-grid">
        <dt>right-click</dt><dd>3-ring material wheel</dd>
        <dt>Q B V F E</dt><dd>hose, fixed, fall, spark, erase</dd>
        <dt>space / R</dt><dd>pause / restart</dd>
      </dl>
    </div>
    <div class="intro-sec">
      <div class="intro-h">controller</div>
      <dl class="intro-grid">
        <dt>L / R stick</dt><dd>move cursor / aim hose</dd>
        <dt>d-pad</dt><dd>up/down speed, left/right size</dd>
        <dt>RT / LT</dt><dd>pour or draw / erase</dd>
        <dt>RB held</dt><dd>material wheel</dd>
        <dt>A / B / X</dt><dd>next tool / erase / pause</dd>
        <dt>Start</dt><dd>menu</dd>
      </dl>
    </div>`;
  const w = wrap.querySelector('.intro-wheel');
  if (w) w.append(icons.icon('wheel', 20));
  return wrap;
}

const INTRO_HIDE_KEY = 'jp.intro.hide';
const introHidden = () => { try { return localStorage.getItem(INTRO_HIDE_KEY) === '1'; } catch { return false; } };
const setIntroHidden = (hide) => { try { if (hide) localStorage.setItem(INTRO_HIDE_KEY, '1'); else localStorage.removeItem(INTRO_HIDE_KEY); } catch { /* ignore */ } };

export function mountIntro({ simpleOn, phoneOn, presets, onLoad, auto }) {
  if (!simpleOn) return;
  ensureStyle();
  // Add a ? help button right before the info button in the top bar.
  const infoBtn = document.getElementById('info-btn');
  let helpBtn = document.getElementById('help-btn');
  if (infoBtn && !helpBtn) {
    helpBtn = document.createElement('button');
    helpBtn.id = 'help-btn';
    helpBtn.className = 'ico';
    helpBtn.dataset.icon = 'help';
    helpBtn.title = 'controls';
    helpBtn.setAttribute('aria-label', 'controls');
    helpBtn.setAttribute('aria-pressed', 'false');
    infoBtn.before(helpBtn);
    icons.fill(helpBtn.parentElement);
  }

  if (enabled('intro') && presets.length) {
    const guide = document.createElement('button');
    guide.id = 'intro-btn';
    guide.textContent = 'Guide';
    guide.setAttribute('aria-haspopup', 'dialog');
    helpBtn.before(guide);
    const show = () => {
      tour.closeTour();
      const rows = document.createElement('div');
      for (const {id, name, description} of presets) {
        const row = document.createElement('div');
        row.className = 'scene-row';
        const image = document.createElement('img');
        image.alt = '';
        image.src = new URL('./scenes/' + id.slice(1) + '.webp', import.meta.url);
        const text = document.createElement('div');
        const title = document.createElement('strong');
        title.textContent = name;
        text.append(title, description);
        const load = document.createElement('button');
        load.textContent = 'Load this';
        load.dataset.scene = id;
        load.setAttribute('aria-label', 'Load this scene, ' + name);
        load.onclick = () => {
          closeModal();
          onLoad(id);
        };
        row.append(image, text, load);
        rows.append(row);
      }
      const dialog = openModal({
        id: 'intro-card',
        title: 'Choose a scene',
        body: rows,
        actions: [{label: 'Play now', primary: true}],
        onClose: () => guide.focus({preventScroll:true}),
      });
      const label = document.createElement('label');
      label.className = 'jp-m-chk';
      const check = document.createElement('input');
      check.id = 'intro-dont-show';
      check.type = 'checkbox';
      check.checked = introHidden();
      check.onchange = () => setIntroHidden(check.checked);
      label.append(check, "Don't show again");
      dialog.querySelector('.jp-m-foot').prepend(label);
    };
    guide.onclick = show;
    if (auto && !introHidden()) show();
  }

  function openControls() {
    tour.closeTour();
    if (helpBtn) helpBtn.setAttribute('aria-pressed', 'true');
    const bodyEl = controlsContent(phoneOn);
    const srcSec = document.createElement('div');
    srcSec.className = 'intro-sec';
    srcSec.innerHTML = `<div class="intro-h">source</div><dl class="intro-grid"><dt>github</dt><dd><a id="repo-link" href="https://github.com/Robincodes-Sandbox/jelly-physics" target="_blank" rel="noopener">Robincodes-Sandbox/jelly-physics</a> (MIT)</dd></dl>`;
    bodyEl.append(srcSec);
    const actions = phoneOn
      ? [
        { label: 'show tour', onClick: () => { closeModal(); tour.openTour({ getHide: introHidden, setHide: setIntroHidden }); return true; } },
        { label: 'close', primary: true },
      ]
      : [{ label: 'close', primary: true }];
    openModal({
      id: 'controls-modal',
      title: 'controls',
      body: bodyEl,
      actions,
      onClose: () => { if (helpBtn) helpBtn.setAttribute('aria-pressed', 'false'); },
    });
  }

  if (helpBtn) {
    helpBtn.onclick = () => {
      if (document.getElementById('controls-modal')) closeModal();
      else openControls();
    };
  }
}
