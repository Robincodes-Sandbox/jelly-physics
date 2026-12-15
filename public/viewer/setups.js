// Named live simulation setups: save current GPU state (terrain, particles, velocities, temperatures,
// wetness, rigid bodies) under a custom name, reload from a dropdown, or delete from the dropdown.
// Persists to notes/setups.php (disk: <repo>/setups/<slug>.json so both browser and local agents can
// inspect/load them), falling back cleanly to localStorage when served without PHP.

import { PLAYGROUNDS } from './playgrounds.js';

const LS_KEY = 'jp.setups.v1';
const ENDPOINT = 'notes/setups.php';
const $ = (id) => document.getElementById(id);

let ctx = null;
let items = [];
let activeId = null;
let pendingCapture = null;
// Static releases have no PHP endpoint. Keep disk saves on the local project host.
let serverMode = location.hostname.endsWith('.projects.localhost') || new URLSearchParams(location.search).get('setups') === 'server' ? null : false;

function slugify(name) {
  const s = name.trim().toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^[-_]+|[-_]+$/g, '').slice(0, 64);
  return s || `setup-${Date.now()}`;
}

function bytesToBase64(bytes) {
  let out = '';
  const chunk = 0x8000;
  for (let i = 0; i < bytes.length; i += chunk) {
    out += String.fromCharCode.apply(null, bytes.subarray(i, i + chunk));
  }
  return btoa(out);
}

function base64ToBytes(b64) {
  const bin = atob(b64);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

function lsRead() {
  try {
    const raw = JSON.parse(localStorage.getItem(LS_KEY) || '{}');
    return raw && typeof raw === 'object' ? raw : {};
  } catch {
    return {};
  }
}

function lsWrite(map) {
  localStorage.setItem(LS_KEY, JSON.stringify(map));
}

async function apiList() {
  if (serverMode !== false) {
    try {
      const res = await fetch(ENDPOINT, { cache: 'no-store' });
      const ct = res.headers.get('content-type') || '';
      if (res.ok && ct.includes('application/json')) {
        const data = await res.json();
        if (Array.isArray(data.setups)) {
          serverMode = true;
          return data.setups;
        }
      }
      serverMode = false;
    } catch {
      serverMode = false;
    }
  }
  const map = lsRead();
  return Object.values(map)
    .map(({ data_b64: _drop, ...meta }) => meta)
    .sort((a, b) => String(b.saved || '').localeCompare(String(a.saved || '')));
}

async function apiGet(id) {
  if (serverMode === true) {
    const res = await fetch(`${ENDPOINT}?id=${encodeURIComponent(id)}`, { cache: 'no-store' });
    if (!res.ok) throw new Error(`setup not found (${res.status})`);
    return res.json();
  }
  const doc = lsRead()[id];
  if (!doc) throw new Error('setup not found');
  return doc;
}

async function apiSave(name, meta, data_b64) {
  if (serverMode === null) await apiList();
  if (serverMode === true) {
    const res = await fetch(ENDPOINT, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ action: 'save', name, meta, data_b64 }),
    });
    const out = await res.json();
    if (!res.ok || !out.ok) throw new Error(out.error || `save failed (${res.status})`);
    return out.setup;
  }
  const id = slugify(name);
  const doc = { version: 1, id, name: name.trim().slice(0, 64), saved: new Date().toISOString(), ...meta, data_b64 };
  const map = lsRead();
  map[id] = doc;
  lsWrite(map);
  const { data_b64: _drop, ...savedMeta } = doc;
  return savedMeta;
}

async function apiDelete(id) {
  if (serverMode === null) await apiList();
  if (serverMode === true) {
    const res = await fetch(ENDPOINT, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ action: 'delete', id }),
    });
    const out = await res.json();
    if (!res.ok || !out.ok) throw new Error(out.error || `delete failed (${res.status})`);
    return;
  }
  const map = lsRead();
  delete map[id];
  lsWrite(map);
}

function captureLive(view) {
  return new Promise((resolve, reject) => {
    const deadline = performance.now() + 2500;
    function poll(now) {
      if (ctx.view() !== view) {
        reject(new Error('the viewer restarted during the setup save'));
        return;
      }
      if (now > deadline) {
        view.cancel_setup_snapshot();
        reject(new Error('timed out waiting for GPU snapshot'));
        return;
      }
      try {
        if (view.request_setup_snapshot()) {
          const bytes = view.take_setup_snapshot();
          if (bytes) {
            resolve(bytes);
            return;
          }
        }
        requestAnimationFrame(poll);
      } catch (error) {
        view.cancel_setup_snapshot();
        reject(error);
      }
    }
    requestAnimationFrame(poll);
  });
}

function fmtCount(n) {
  return n >= 1000 ? `${(n / 1000).toFixed(1)}k` : String(n);
}

function qualityName(d) {
  return d >= 3 ? 'high' : d === 2 ? 'med' : 'low';
}

function setLabel(text) {
  const now = $('setups-btn')?.querySelector('.now');
  if (now) now.textContent = text || 'load';
}

function flashSave(text) {
  const b = $('setup-save');
  if (!b) return;
  b.textContent = text;
  b.classList.add('saved-ok');
  clearTimeout(b._t);
  b._t = setTimeout(() => {
    b.textContent = 'save';
    b.classList.remove('saved-ok');
  }, 1300);
}

function closeMenu() {
  const list = $('setups-list');
  const btn = $('setups-btn');
  if (list) list.hidden = true;
  if (btn) btn.setAttribute('aria-expanded', 'false');
}

function closePopover() {
  const pop = $('setup-pop');
  if (pop) pop.hidden = true;
  pendingCapture = null;
}

function renderList() {
  const list = $('setups-list');
  if (!list) return;
  list.replaceChildren();
  const builtins = ctx.canPlaygrounds() ? PLAYGROUNDS : [];
  for (const s of [...builtins, ...items]) {
    const builtin = builtins.includes(s);
    const row = document.createElement('div');
    row.className = 'setup-row' + (s.id === activeId ? ' on' : '');
    row.dataset.id = s.id;
    if (builtin) row.dataset.preset = '';

    const loadBtn = document.createElement('button');
    loadBtn.type = 'button';
    loadBtn.className = 'setup-item';
    loadBtn.setAttribute('role', 'option');
    loadBtn.setAttribute('aria-selected', String(s.id === activeId));

    const nm = document.createElement('span');
    nm.className = 'nm';
    nm.textContent = s.name;

    const sub = document.createElement('small');
    const parts = [];
    if (s.particles > 0) parts.push(`${fmtCount(s.particles)} px`);
    if (s.bodies > 0) parts.push(`${s.bodies} ${s.bodies === 1 ? 'body' : 'bodies'}`);
    if (!parts.length && s.ground_px > 0) parts.push(`${fmtCount(s.ground_px)} wall`);
    parts.push(qualityName(s.density || 1));
    sub.textContent = builtin ? s.description : parts.join(' · ');

    loadBtn.append(nm, sub);
    loadBtn.onclick = () => {
      closeMenu();
      loadById(s.id).catch((error) => ctx.onError(error));
    };

    row.append(loadBtn);
    if (builtin) { list.append(row); continue; }
    const delBtn = document.createElement('button');
    delBtn.type = 'button';
    delBtn.className = 'setup-del';
    delBtn.textContent = '×';
    delBtn.title = `delete "${s.name}"`;
    delBtn.setAttribute('aria-label', `delete ${s.name}`);
    delBtn.onclick = async (e) => {
      e.stopPropagation();
      await removeById(s.id);
    };

    row.append(delBtn);
    list.append(row);
  }
  if (ctx.canPlaygrounds()) {
    const walls = document.createElement('button');
    walls.className = 'setup-walls';
    walls.type = 'button';
    walls.textContent = 'Remove walls';
    walls.onclick = () => { closeMenu(); ctx.removeWalls(); };
    list.append(walls);
  }
}

export async function refresh() {
  items = await apiList();
  if (activeId && !PLAYGROUNDS.some((s) => s.id === activeId) && !items.some((s) => s.id === activeId)) {
    activeId = null;
    setLabel('load');
  }
  renderList();
  return items;
}

export async function saveNamed(name, captured = null) {
  const clean = String(name || '').trim();
  if (!clean || !ctx) throw new Error('name required');
  const view = ctx.view();
  if (!view) throw new Error('WebGPU view required to save setups');

  const cap = captured || (await captureCurrent());
  const saved = await apiSave(clean, cap.meta, cap.data_b64);
  activeId = saved.id;
  setLabel(saved.name);
  await refresh();
  flashSave('saved');
  return saved;
}

async function captureCurrent() {
  const view = ctx.view();
  if (!view) throw new Error('no GPU view');
  const summary = JSON.parse(view.setup_summary());
  const bytes = await captureLive(view);
  return {
    meta: {
      ...summary,
      scale: ctx.scale(),
      backdrop: ctx.backdrop(),
      paused: ctx.paused(),
    },
    data_b64: bytesToBase64(bytes),
  };
}

export function selectPlayground(builtin) {
  ctx.afterLoad({ paused: false });
  activeId = builtin.id;
  setLabel(builtin.name);
  renderList();
}

export async function loadById(idOrName) {
  if (!ctx) throw new Error('setups not initialised');
  const q = String(idOrName || '').trim();
  const builtin = ctx.canPlaygrounds() && PLAYGROUNDS.find((s) => s.id === q);
  if (builtin) {
    await ctx.loadPlayground(builtin.id);
    selectPlayground(builtin);
    return { setup: builtin };
  }
  if (!items.length) await refresh();
  const match = items.find((s) => s.id === q || s.name.toLowerCase() === q.toLowerCase());
  const id = match ? match.id : slugify(q);
  const doc = await apiGet(id);
  const bytes = base64ToBytes(doc.data_b64);

  // Align backdrop, quality density, and world scale before restoring pixels so dimensions match cleanly.
  await ctx.prepare({
    density: doc.density,
    scale: doc.scale,
    backdrop: doc.backdrop,
  });

  const view = ctx.view();
  if (!view) throw new Error('WebGPU view unavailable after prepare');
  const result = JSON.parse(view.load_setup_snapshot(bytes));
  ctx.afterLoad(doc);
  activeId = doc.id;
  setLabel(doc.name);
  renderList();
  return { setup: doc, result };
}

export async function removeById(id) {
  if (PLAYGROUNDS.some((s) => s.id === id)) return false;
  await apiDelete(id);
  if (activeId === id) {
    activeId = null;
    setLabel('load');
  }
  await refresh();
}

export function syncVisibility(hasGpu) {
  const wrap = $('setups-wrap');
  if (wrap) wrap.hidden = !hasGpu;
}

export function init(callbacks) {
  ctx = callbacks;
  const btn = $('setups-btn');
  const list = $('setups-list');
  const saveBtn = $('setup-save');
  const pop = $('setup-pop');
  const input = $('setup-name');
  const okBtn = $('setup-ok');
  const cancelBtn = $('setup-cancel');
  if (!btn || !list || !saveBtn || !pop || !input) return;

  btn.onclick = (e) => {
    e.stopPropagation();
    const opening = list.hidden;
    closePopover();
    if (opening) {
      renderList();
      list.hidden = false;
      btn.setAttribute('aria-expanded', 'true');
      refresh().catch((error) => ctx.onError(error));
    } else {
      closeMenu();
    }
  };

  saveBtn.onclick = async (e) => {
    e.stopPropagation();
    closeMenu();
    if (!pop.hidden) {
      closePopover();
      return;
    }
    const view = ctx.view();
    if (!view) return;
    // Capture the exact state at the moment Save is pressed so the scene doesn't drift while typing a name.
    saveBtn.disabled = true;
    try {
      pendingCapture = await captureCurrent();
      pop.hidden = false;
      const current = items.find((s) => s.id === activeId);
      input.value = current ? current.name : '';
      input.focus();
      input.select();
    } catch (err) {
      console.error('setup capture failed:', err);
      flashSave('err');
    } finally {
      saveBtn.disabled = false;
    }
  };

  const commitSave = async () => {
    const name = input.value.trim();
    if (!name) {
      input.focus();
      return;
    }
    const cap = pendingCapture;
    okBtn.disabled = true;
    try {
      await saveNamed(name, cap);
      closePopover();
    } catch (err) {
      console.error('setup save failed:', err);
      flashSave('err');
    } finally {
      okBtn.disabled = false;
    }
  };

  okBtn.onclick = commitSave;
  cancelBtn.onclick = closePopover;
  input.onkeydown = (e) => {
    e.stopPropagation();
    if (e.key === 'Enter') { e.preventDefault(); commitSave(); }
    if (e.key === 'Escape') { e.preventDefault(); closePopover(); }
  };

  document.addEventListener('pointerdown', (e) => {
    if (!list.hidden && !$('setups-drop')?.contains(e.target)) closeMenu();
    if (!pop.hidden && !pop.contains(e.target) && e.target !== saveBtn) closePopover();
  });

  refresh();
}

export function api() {
  return {
    list: () => refresh(),
    save: (name) => saveNamed(name),
    load: (idOrName) => loadById(idOrName),
    remove: (id) => removeById(id),
  };
}
