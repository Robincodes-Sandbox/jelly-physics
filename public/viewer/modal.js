// Unified pixel-style modal format for desktop and phone, plus the non-blocking controls intro on load.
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

/* Non-blocking controls card on load, using the exact same pixel modal frame. */
#intro-card {
  position: fixed; right: var(--pad); bottom: var(--pad); z-index: 9;
  width: min(312px, calc(100vw - 24px));
}
body.phone #intro-card {
  left: 8px; right: 8px; bottom: calc(8px + env(safe-area-inset-bottom));
  width: auto; z-index: 13;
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
    else if (e.key === 'Enter' && primaryBtn) { e.preventDefault(); e.stopPropagation(); primaryBtn.click(); }
    else if (e.key !== 'Tab') e.stopPropagation();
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

export function mountIntro({ simpleOn, phoneOn }) {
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

  // On mobile, show the 3-step spotlight + arrow + animated GIF tour on load (unless dismissed permanently).
  // On desktop, show the non-blocking floating pixel card on load so the user can pour immediately while reading controls.
  let card = null;
  let chk = null;
  const dismiss = () => { if (card) card.hidden = true; tour.closeTour(); };

  if (enabled('intro') && phoneOn) {
    if (!introHidden()) tour.openTour({ getHide: introHidden, setHide: setIntroHidden });
  } else if (enabled('intro')) {
    card = document.createElement('aside');
    card.id = 'intro-card';
    card.className = 'jp-modal';
    card.setAttribute('aria-label', 'controls');
    card.hidden = introHidden();

    const head = document.createElement('div');
    head.className = 'jp-m-head';
    const title = document.createElement('span');
    title.className = 'jp-m-title';
    title.textContent = 'controls';
    const closeBtn = document.createElement('button');
    closeBtn.type = 'button';
    closeBtn.className = 'jp-m-x';
    closeBtn.textContent = 'x';
    closeBtn.setAttribute('aria-label', 'dismiss controls');
    head.append(title, closeBtn);

    const body = document.createElement('div');
    body.className = 'jp-m-body';
    body.append(controlsContent(false));

    const foot = document.createElement('div');
    foot.className = 'jp-m-foot';
    const chkWrap = document.createElement('label');
    chkWrap.className = 'jp-m-chk';
    chk = document.createElement('input');
    chk.id = 'intro-dont-show';
    chk.type = 'checkbox';
    chk.checked = introHidden();
    chk.onchange = () => setIntroHidden(chk.checked);
    chkWrap.append(chk, "don't show again");
    foot.append(chkWrap);
    const ok = document.createElement('button');
    ok.type = 'button';
    ok.className = 'jp-m-ok';
    ok.textContent = 'got it';
    foot.append(ok);

    card.append(head, body, foot);
    closeBtn.onclick = dismiss;
    ok.onclick = dismiss;
    document.body.append(card);

    // Light the arrow/WASD caps live while held.
    for (const [type, down] of [['keydown', true], ['keyup', false]]) {
      addEventListener(type, (e) => {
        if (card.hidden) return;
        const k = { w: 'ArrowUp', s: 'ArrowDown', a: 'ArrowLeft', d: 'ArrowRight' }[e.key.toLowerCase()] ?? e.key;
        card.querySelector(`.cap[data-k="${k}"]`)?.classList.toggle('down', down && !e.target.closest?.('select, input, textarea'));
      });
    }
    addEventListener('blur', () => { for (const c of card.querySelectorAll('.cap.down')) c.classList.remove('down'); });
  }

  function openControls() {
    dismiss();
    if (helpBtn) helpBtn.setAttribute('aria-pressed', 'true');
    const bodyEl = controlsContent(phoneOn);
    const srcSec = document.createElement('div');
    srcSec.className = 'intro-sec';
    srcSec.innerHTML = `<div class="intro-h">source</div><dl class="intro-grid"><dt>github</dt><dd><a id="repo-link" href="https://github.com/Robincodes-Sandbox/jelly-physics" target="_blank" rel="noopener">Robincodes-Sandbox/jelly-physics</a> (MIT)</dd></dl>`;
    bodyEl.append(srcSec);
    const toggle = document.createElement('label');
    toggle.className = 'jp-m-chk';
    toggle.style.marginTop = '10px';
    const box = document.createElement('input');
    box.type = 'checkbox';
    box.checked = introHidden();
    box.onchange = () => { setIntroHidden(box.checked); if (chk) chk.checked = box.checked; };
    toggle.append(box, "don't show on load");
    bodyEl.append(toggle);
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
