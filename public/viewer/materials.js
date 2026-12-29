// The material editor (pixel-game-4#229): every material's parameters, changed by hand, kept in this browser, laid
// over the built-in table for the viewers built from then on. The wasm does the work (crates/web/src/materials.rs):
// the fields and the built-in rows come from it, every change goes through the table's own contract and the sanity
// checks before it is kept, and export and import are its `data/materials.toml` row format. A value refused is not
// kept, and the field says why. Both paths bake the table when a viewer is built, so changes take effect on apply,
// which restarts the scene. A window beside the materials: the list of every material, each with its default or custom
// switch, and the chosen one's fields by group, each with its unit, its default and a reset.
// Stored as { version, rows: { name: { on, values: { key: value, or null where the key is taken out } } } }; a row
// switched off keeps its values and the viewers use the built-in row.

import { download } from './tools.js';

const KEY = 'jp-materials-v1';
const FAIL = 0xffffffff;
const $ = (id) => document.getElementById(id);
let jp, gpu, ask, restart;
// jp_materials_defaults: { version, groups, fields: [{ key, kind, choices, group, unit, range, slider }],
// materials: [{ name, family, keys, required, values }] }.
let schema = null;
let store = { version: 1, rows: {} };
// The rows the viewers are built over now, and their materials; why the saved rows were refused, if they were.
let applied = '', appliedNames = [], refused = '';
let picked = '';

const enc = new TextEncoder();
const read = (ptr, n) => new TextDecoder().decode(new Uint8Array(jp.memory.buffer, ptr, n).slice());
// `fn` over `text` in the inbox: { text } from the outbox, or { error }.
function call(fn, text, ...args) {
  const b = enc.encode(text);
  { const to = jp.jp_inbox(b.length); new Uint8Array(jp.memory.buffer, to, b.length).set(b); }
  // A u32 comes back from the wasm as an i32.
  const n = jp[fn](...args) >>> 0;
  if (n === FAIL) return { error: read(jp.jp_error(), jp.jp_error_len()).replace(/^materials: /, '') };
  return { text: n ? read(jp.jp_outbox(), n) : '' };
}

const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const isTable = (v) => v !== null && typeof v === 'object' && !Array.isArray(v);
const toml = (v) => (v === null ? '""' : Array.isArray(v) ? `[${v.join(', ')}]` : isTable(v) ? `{ ${Object.entries(v).map(([k, x]) => `${k} = ${toml(x)}`).join(', ')} }` : typeof v === 'string' ? JSON.stringify(v) : String(v));
const shown = (v) => (v === undefined || v === null ? '' : Array.isArray(v) ? v.join(', ') : isTable(v) ? Object.entries(v).map(([k, x]) => `${k} ${shown(x)}`).join('; ') : String(v));
const mat = (name) => schema.materials.find((m) => m.name === name);
const field = (key) => schema.fields.find((f) => f.key === key);
// The rows switched on with something changed, in table order, as [name, values].
const custom = (rows) => schema.materials.filter((m) => rows[m.name]?.on && Object.keys(rows[m.name].values).length).map((m) => [m.name, rows[m.name].values]);
const isCustom = (name) => custom(store.rows).some(([n]) => n === name);
// [name, values] pairs as override rows, the keys in the fields' order.
function rowsText(list) {
  return list.map(([name, values]) => `[[material]]\nname = ${JSON.stringify(name)}\n${schema.fields.filter((f) => f.key in values).map((f) => `${f.key} = ${toml(values[f.key])}\n`).join('')}`).join('\n');
}
// A row switched on with nothing changed is no row.
function tidy(rows) {
  for (const [n, r] of Object.entries(rows)) if (!Object.keys(r.values).length) delete rows[n];
  return rows;
}

function save() {
  try { localStorage.setItem(KEY, JSON.stringify(store)); } catch (e) { say(`not saved: ${e.message}`, true); }
}
function loadStore() {
  let s = null;
  try { s = JSON.parse(localStorage.getItem(KEY) ?? 'null'); } catch { s = null; }
  if (s?.version === schema.version && s.rows && typeof s.rows === 'object') store = { version: schema.version, rows: tidy(s.rows) };
}

// Builds every viewer from here on over `text`'s rows, on both paths; the error, or ''.
function use(text) {
  const r = call('jp_materials_use', text);
  if (r.error) return r.error;
  try { gpu.materials(text); } catch (e) { return e.message; }
  applied = text;
  appliedNames = text ? custom(store.rows).map(([n]) => n) : [];
  return '';
}

// After the wasm loads, before the first viewer: the saved rows in use, the window built. False on a build without
// the editor's exports.
export function init(deps) {
  ({ jp, gpu, ask, restart } = deps);
  if (!jp.jp_materials_defaults || !jp.jp_outbox) return false;
  const d = call('jp_materials_defaults', '');
  if (d.error) return false;
  schema = JSON.parse(d.text);
  store.version = schema.version;
  loadStore();
  refused = use(rowsText(custom(store.rows)));
  if (refused) { use(''); console.warn('saved materials refused:', refused); }
  build();
  $('mat-all').hidden = false;
  $('mat-all').onclick = () => open();
  $('mat-all').classList.toggle('custom', appliedNames.length > 0);
  return true;
}

// For the guard's notice: the custom materials the run is built over, if any.
export function blame() {
  return appliedNames.length ? `; custom materials: ${appliedNames.join(', ')}` : '';
}

// A palette button: the edit control (drawn by CSS, so the button's text stays the material's name) and the custom mark.
export function mark(b, name) {
  if (!schema || !mat(name)) return;
  const ed = document.createElement('span');
  ed.className = 'ed';
  ed.title = `edit ${name}'s parameters`;
  ed.onclick = (e) => { e.stopPropagation(); open(name); };
  b.append(ed);
  b.dataset.mat = name;
  b.classList.toggle('custom', isCustom(name));
}
function marks() {
  for (const b of document.querySelectorAll('#palette button[data-mat]')) b.classList.toggle('custom', isCustom(b.dataset.mat));
  $('mat-all').classList.toggle('custom', custom(store.rows).length > 0);
}

const el = (tag, props = {}, ...kids) => { const e = Object.assign(document.createElement(tag), props); e.append(...kids); return e; };
function build() {
  const scope = el('select', { id: 'ed-scope', title: 'which rows' });
  for (const [v, t] of [['one', 'this material'], ['custom', 'custom rows'], ['all', 'every row']]) scope.append(el('option', { value: v, textContent: t }));
  const whole = el('select', { id: 'ed-whole', title: 'changed keys only, or every key of a row' });
  for (const [v, t] of [['0', 'changes'], ['1', 'whole rows']]) whole.append(el('option', { value: v, textContent: t }));
  const file = el('input', { type: 'file', accept: '.toml,text/plain', hidden: true });
  file.onchange = async () => { if (file.files[0]) { $('ed-text').value = await file.files[0].text(); importText($('ed-text').value); } file.value = ''; };
  const btn = (id, text, title, onclick) => el('button', { id, textContent: text, title, onclick });
  const win = el('section', { id: 'ed-win', hidden: true },
    el('div', { className: 'win-bar' }, el('span', { className: 'lbl', textContent: 'material editor' }), btn('ed-close', 'x', 'close the editor', () => { win.hidden = true; })),
    el('div', { id: 'ed-body' }, el('div', { id: 'ed-list' }), el('div', { id: 'ed-fields' })),
    el('div', { className: 'ed-foot' },
      el('div', { className: 'row' }, el('span', { id: 'ed-state' }), btn('ed-apply', 'apply', 'restart the scene with these materials', apply),
        btn('ed-reset-all', 'reset all', 'every material back to its built-in values', resetAll)),
      el('div', { className: 'row' }, scope, whole, btn('ed-export', 'export', 'the rows as data/materials.toml text, below', exportText),
        btn('ed-save', 'save file', 'the text below as a file', () => download(new Blob([$('ed-text').value], { type: 'text/plain' }), `materials-${scope.value}.toml`)),
        btn('ed-import', 'import', 'the rows in the text below', () => importText($('ed-text').value)), btn('ed-file', 'load file', 'import a .toml file', () => file.click()), file),
      el('textarea', { id: 'ed-text', spellcheck: false, placeholder: '[[material]] rows to import, or an export' }),
      el('div', { id: 'ed-msg' })));
  win.setAttribute('aria-label', 'material editor');
  document.body.append(win);
  say(refused ? `saved materials refused, running on the built-in table: ${refused}` : '', !!refused);
}

function say(text, bad = false) {
  const m = $('ed-msg');
  if (!m) return;
  m.textContent = text;
  m.classList.toggle('bad', bad);
}

export function open(name) {
  if (!schema) return;
  picked = name ?? (picked || schema.materials[0].name);
  $('ed-win').hidden = false;
  render();
}

function render() {
  const list = $('ed-list');
  list.replaceChildren();
  for (const m of schema.materials) {
    const r = store.rows[m.name];
    const row = el('div', { className: 'ed-row' });
    row.dataset.name = m.name;
    row.classList.toggle('on', m.name === picked);
    row.classList.toggle('custom', isCustom(m.name));
    const tog = el('button', { className: 'tog', textContent: r?.on ? 'custom' : 'default', disabled: !r, title: r ? 'use your values, or the built-in ones (yours are kept)' : 'nothing changed' });
    tog.setAttribute('aria-pressed', String(!!r?.on));
    tog.onclick = () => { r.on = !r.on; save(); render(); };
    row.append(el('button', { className: 'ed-name', textContent: m.name, title: m.family, onclick: () => { picked = m.name; render(); } }), tog);
    list.append(row);
  }
  fields();
  const due = rowsText(custom(store.rows)) !== applied;
  $('ed-state').textContent = `${custom(store.rows).length} custom${due ? ', not applied' : ''}`;
  $('ed-apply').classList.toggle('due', due);
  marks();
}

function fields() {
  const m = mat(picked);
  const r = store.rows[picked];
  const box = $('ed-fields');
  box.replaceChildren();
  box.classList.toggle('off', !!r && !r.on);
  box.append(el('div', { className: 'ed-head' },
    el('span', { textContent: `${m.name}, ${m.family}${r && !r.on ? ': the built-in values in use, yours kept' : ''}` }),
    el('button', { className: 'rs', textContent: 'reset', title: `${m.name} back to its built-in values`, disabled: !r, onclick: () => { delete store.rows[picked]; save(); render(); } })));
  for (const g of schema.groups) {
    const fs = schema.fields.filter((f) => f.group === g && m.keys.includes(f.key));
    if (!fs.length) continue;
    box.append(el('h3', { textContent: g }));
    for (const f of fs) box.append(fieldRow(m, r, f));
  }
}

function fieldRow(m, r, f) {
  const changed = !!r && f.key in r.values;
  const now = changed ? r.values[f.key] : m.values[f.key];
  if (f.kind === 'table') return tableRow(m, r, f, changed, now);
  const row = el('div', { className: `ed-f${changed ? ' chg' : ''}` });
  row.dataset.field = f.key;
  const why = el('div', { className: 'why' });
  let input;
  if (f.kind === 'choice' || f.kind === 'bool') {
    input = el('select', {});
    if (!m.required.includes(f.key)) input.append(el('option', { value: '', textContent: 'unset' }));
    for (const c of f.kind === 'bool' ? ['true', 'false'] : f.choices) input.append(el('option', { value: c, textContent: c }));
    input.value = shown(now);
    input.onchange = () => commit(f, input.value, row, why);
  } else {
    input = el('input', { type: 'text', value: shown(now), placeholder: 'unset', title: f.range, spellcheck: false });
    input.onchange = () => commit(f, input.value, row, why);
  }
  const reset = el('button', { className: 'rs', textContent: 'reset', title: `back to ${shown(m.values[f.key]) || 'unset'}`, onclick: () => { delete r.values[f.key]; tidy(store.rows); save(); render(); } });
  reset.style.visibility = changed ? 'visible' : 'hidden';
  row.append(el('span', { className: 'k', textContent: f.key, title: f.key }), input, reset);
  const sl = f.kind === 'float' && f.slider;
  if (sl) {
    const log = sl.scale === 'log';
    const [lo, hi] = log ? [Math.log10(sl.lo), Math.log10(sl.hi)] : [sl.lo, sl.hi];
    const range = el('input', { type: 'range', min: lo, max: hi, step: (hi - lo) / sl.steps });
    const x = Number(now);
    if (Number.isFinite(x) && (!log || x > 0)) range.value = log ? Math.log10(x) : x;
    const of = () => (log ? Number((10 ** Number(range.value)).toPrecision(3)) : Number(Number(range.value).toFixed(6)));
    range.oninput = () => { input.value = String(of()); };
    range.onchange = () => commit(f, String(of()), row, why);
    row.append(range);
  }
  row.append(el('span', { className: 'd', textContent: `default ${shown(m.values[f.key]) || 'unset'}${f.unit ? ` ${f.unit}` : ''}${f.range ? `; ${f.range}` : ''}` }), why);
  return row;
}

// An inline table (pore water, wetting): an input a part, each its own kind; a part left empty is left out, and every
// part empty takes the key out. The whole table is checked as one value, as the file writes it.
function tableRow(m, r, f, changed, now) {
  const row = el('div', { className: `ed-f ed-t${changed ? ' chg' : ''}` });
  row.dataset.field = f.key;
  const why = el('div', { className: 'why' });
  const reset = el('button', { className: 'rs', textContent: 'reset', title: `back to ${shown(m.values[f.key]) || 'unset'}`, onclick: () => { delete r.values[f.key]; tidy(store.rows); save(); render(); } });
  reset.style.visibility = changed ? 'visible' : 'hidden';
  row.append(el('span', { className: 'k', textContent: f.key, title: f.key }), el('span', {}), reset);
  for (const p of f.choices) {
    const input = el('input', { type: 'text', value: shown(now?.[p.key]), placeholder: 'unset', title: p.range, spellcheck: false });
    input.dataset.part = p.key;
    input.onchange = () => {
      const t = input.value.trim();
      const pv = t === '' ? { v: undefined } : parse({ ...p, key: `${f.key}.${p.key}` }, { required: [], values: {}, family: m.family }, t);
      if (pv.error) { row.classList.add('bad'); why.textContent = pv.error; return; }
      const next = { ...(isTable(now) ? now : {}) };
      if (pv.v === undefined) delete next[p.key]; else next[p.key] = pv.v;
      commit(f, Object.keys(next).length ? next : '', row, why);
    };
    row.append(el('span', { className: 'k p', textContent: p.key, title: p.range }), input, el('span', { className: 'u', textContent: p.unit }));
  }
  row.append(el('span', { className: 'd', textContent: `default ${shown(m.values[f.key]) || 'unset'}${f.range ? `; ${f.range}` : ''}` }), why);
  return row;
}

// A typed value as its kind: { v }, { v: null } to take an optional key out, { v: undefined } for no change, or { error }.
function parse(f, m, raw) {
  if (isTable(raw)) return { v: raw };
  const t = String(raw).trim();
  if (t === '') {
    if (m.required.includes(f.key)) return { error: `${f.key} is required for a ${m.family}` };
    return { v: f.key in m.values ? null : undefined };
  }
  if (f.kind === 'float') { const x = Number(t); return Number.isFinite(x) ? { v: x } : { error: `${f.key} is a number` }; }
  if (f.kind === 'int') { const x = Number(t); return Number.isInteger(x) && x >= 0 ? { v: x } : { error: `${f.key} is a whole number, 0 or more` }; }
  if (f.kind === 'rgb') {
    const hex = /^#?([0-9a-f]{6})$/i.exec(t);
    const c = hex ? [0, 2, 4].map((i) => parseInt(hex[1].slice(i, i + 2), 16)) : t.replace(/^\[|\]$/g, '').split(/[\s,]+/).map(Number);
    return c.length === 3 && c.every((x) => Number.isInteger(x) && x >= 0 && x <= 255) ? { v: c } : { error: `${f.key} is r, g, b (each 0 to 255) or #rrggbb` };
  }
  if (f.kind === 'bool') return t === 'true' || t === 'false' ? { v: t === 'true' } : { error: `${f.key} is true or false` };
  return { v: t };
}

// A field's new value, kept only if the whole set passes the table's contract and the sanity checks.
function commit(f, raw, row, why) {
  const m = mat(picked);
  const p = parse(f, m, raw);
  const bad = (e) => { row.classList.add('bad'); why.textContent = e; };
  if (p.error) return bad(p.error);
  const next = structuredClone(store.rows);
  const r = (next[picked] ??= { on: true, values: {} });
  r.on = true;
  if (p.v === undefined || same(p.v, m.values[f.key])) delete r.values[f.key];
  else r.values[f.key] = p.v;
  tidy(next);
  const c = call('jp_materials_check', rowsText(custom(next)));
  if (c.error) return bad(c.error);
  store.rows = next;
  save();
  say('');
  render();
}

function apply() {
  const why = use(rowsText(custom(store.rows)));
  if (why) { say(`not applied: ${why}`, true); return; }
  refused = '';
  say(appliedNames.length ? `restarted with ${appliedNames.join(', ')}` : 'restarted on the built-in table');
  render();
  restart();
}

function resetAll() {
  ask('Every material goes back to its built-in values. Your changes are deleted from this browser; export them first to keep them.', 'reset all', () => {
    store.rows = {};
    save();
    say('every material back to its built-in values; apply to restart with them');
    render();
  });
}

function exportText() {
  const scope = $('ed-scope').value;
  const r = store.rows[picked];
  const list = scope === 'one' ? [[picked, r?.on ? r.values : {}]] : custom(store.rows);
  if (scope === 'custom' && !list.length) { say('no custom materials to export', true); return; }
  const out = call('jp_materials_export', rowsText(list), scope === 'all' ? 1 : 0, Number($('ed-whole').value));
  if (out.error) { say(out.error, true); return; }
  $('ed-text').value = out.text;
  say(`${scope === 'one' ? picked : scope === 'all' ? 'every row' : `${list.length} custom rows`} as ${$('ed-whole').value === '1' ? 'whole rows' : 'changes'}`);
}

// Rows from text, checked by the wasm as an import and then with the rest: each row named replaces that material's
// values, switched on; nothing is kept if any of it is refused.
function importText(text) {
  const r = call('jp_materials_import', text);
  if (r.error) { say(`import refused: ${r.error}`, true); return; }
  const rows = JSON.parse(r.text).rows;
  const next = structuredClone(store.rows);
  for (const { name, values } of rows) next[name] = { on: true, values };
  tidy(next);
  const c = call('jp_materials_check', rowsText(custom(next)));
  if (c.error) { say(`import refused: ${c.error}`, true); return; }
  store.rows = next;
  save();
  say(`imported ${rows.length} row${rows.length === 1 ? '' : 's'}; apply to restart with them`);
  render();
}
